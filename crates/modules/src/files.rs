//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The files of a sensor: a flat list of a few names, and every file as it is, in one piece.
//!
//! ```text
//! page 0    the superblock: the list of the files
//! page 1    its backup
//! page 2    the files, in any order
//! ```
//!
//! No file is special. The firmware only [starts](crate::programs) the one with the name `boot` first, and `main` if
//! there is no good boot.
//!
//! # One way to change anything
//!
//! 1. Write the file into free pages, also if only one number in it is new.
//! 2. Write the backup, and check it.
//! 3. Write the superblock. Now the new file is there, and the pages of the old one are free.
//!
//! So nothing that is still needed is ever overwritten, and one of the two is good at every moment. If the power fails
//! on the way, [`Files::new`] takes the good one and writes the other again.
//!
//! doc/files.md shows the bytes.

mod change;

pub use change::CHANGE;

use mote_machine::function::{self, Function};
use mote_machine::program::{checksum, checksum_of_more, long, Program};

use crate::programs::{name, Name, Store, LETTERS};

/// The flash of a chip, as far as it belongs to the files.
pub trait Flash {
    /// Where a file lies, in one number: `u32` is enough for small pages, and large ones need `u64`.
    type Place: Place;
    /// How many bytes are erased and written at once: 64 on one chip, 4,096 on another.
    fn page_size(&self) -> usize;
    /// Everything there is, to read.
    fn bytes(&self) -> &[u8];
    /// Write four bytes. The words of a page come one after the other: with the first one the page has to be erased,
    /// and with the last one it has to be written.
    fn write(&mut self, position: usize, word: u32);
}

/// The first pages are the superblock and its backup.
pub const SUPERBLOCKS: usize = 2;
/// The first byte of a superblock: `f` for files, and the version of this format.
const SUPERBLOCK: u32 = 0xf1;
/// Pages up to this size are small. A chip has few of them, so an entry has only one byte for a page.
const SMALL: usize = 256;
/// Lengths in it: what stands in front of the entries, and the checksum in the last bytes.
const HEAD: usize = 4;
const CHECKSUM: usize = 4;
/// This stands for no entry. It is behind the end of every superblock, because no page is larger.
const NONE: usize = 4096;
/// No file has so many numbers. This is only here so that nothing is multiplied to more than 32 bits.
const TOO_MANY: usize = 0x0fff_ffff;

/// Where a file lies: its first page, the pages that are allocated, and how many bytes of them are used. If there is no
/// such file, all three are 0.
pub trait Place: Copy {
    fn new(first_page: usize, pages: usize, length: usize) -> Self;
    fn first_page(self) -> usize;
    fn pages(self) -> usize;
    fn length(self) -> usize;
}

/// From the lowest byte on: one byte, one byte and two bytes. An entry for small pages has the same. No length is too long
/// for two bytes, because 255 pages of 256 bytes are less than 64 KB.
impl Place for u32 {
    fn new(first_page: usize, pages: usize, length: usize) -> u32 {
        (first_page | pages << 8 | length << 16) as u32
    }

    fn first_page(self) -> usize {
        self as usize & 0xff
    }

    fn pages(self) -> usize {
        self as usize >> 8 & 0xff
    }

    fn length(self) -> usize {
        self as usize >> 16
    }
}

/// Twice as much for each of them, as in an entry for large pages.
impl Place for u64 {
    fn new(first_page: usize, pages: usize, length: usize) -> u64 {
        (first_page | pages << 16) as u64 | (length as u64) << 32
    }

    fn first_page(self) -> usize {
        self as usize & 0xffff
    }

    fn pages(self) -> usize {
        self as usize >> 16 & 0xffff
    }

    fn length(self) -> usize {
        (self >> 32) as usize
    }
}

/// A file as its entry has it, without the name.
#[derive(Clone, Copy)]
pub struct File<P> {
    /// Where the entry is in the superblock.
    entry: usize,
    place: P,
}

impl<P: Place> File<P> {
    pub fn exists(self) -> bool {
        self.place.first_page() != 0
    }

    pub fn first_page(self) -> usize {
        self.place.first_page()
    }

    /// The pages that belong to it.
    pub fn pages(self) -> usize {
        self.place.pages()
    }

    /// How many bytes of them are used.
    pub fn length(self) -> usize {
        self.place.length()
    }
}

/// All files, and what runs. `F` is the flash of a chip, or the one that the PC plays.
///
/// Pages are kept in two bytes each. So all of this is small, and the chip needs no function that copies memory.
pub struct Files<F> {
    flash: F,
    /// The memory that programs have here, in cells. A program that needs more does not get in.
    cells: usize,
    /// The page of the good superblock: 0, or 1 for the backup.
    superblock: u16,
    /// The first page of the program that runs. Nobody may take it away.
    running: u16,
    /// The first page of the program that `run` asked for, or 0.
    next: u16,
    /// The flash did not take a superblock. From then on nothing is written, so that all files stay readable.
    worn_out: bool,
}

impl<F: Flash> Files<F> {
    /// Look for the files. If the power failed during a change, this puts the superblocks in order. In a new flash it
    /// writes two empty ones.
    pub fn new(flash: F, cells: usize) -> Files<F> {
        let mut files = Files { flash, cells, superblock: 0, running: 0, next: 0, worn_out: false };
        files.running = files.nowhere() as u16;
        // Both describe files that are still there. So if the power failed between the two, either of them will do.
        if files.sum(0).is_none() {
            files.superblock = 1;
            if files.sum(1).is_none() {
                // The first one is made of nothing but zeros.
                files.superblock = files.running;
                files.write_superblock(NONE, NONE, 0, Place::new(0, 0, 0));
            }
        }
        if files.sum(0) != files.sum(1) {
            files.write_superblock(NONE, NONE, 0, Place::new(0, 0, 0));
        }
        files
    }

    pub fn flash(&self) -> &F {
        &self.flash
    }

    /// Give the flash back.
    pub fn into_flash(self) -> F {
        self.flash
    }

    fn page_size(&self) -> usize {
        self.flash.page_size()
    }

    /// Whether the pages are large, as on the ESP32-C6. A chip has only one kind, and the compiler leaves everything out
    /// that is for the other one.
    fn is_large(&self) -> bool {
        self.page_size() > SMALL
    }

    /// A page behind the end of every flash. What is read there is 0. An entry can only have pages below this one.
    fn nowhere(&self) -> usize {
        if self.is_large() {
            0xffff
        } else {
            0xff
        }
    }

    /// How many pages files can use.
    fn pages(&self) -> usize {
        self.flash.bytes().len() / self.page_size()
    }

    /// Four bytes. Behind the end of the flash there are only zeros.
    #[inline(never)] // copies of this in many places would make the fast firmware 400 bytes larger
    fn word(&self, position: usize) -> u32 {
        long(self.flash.bytes(), position) as u32
    }

    /// Everything from the beginning of a page.
    pub fn from(&self, page: usize) -> &[u8] {
        self.flash.bytes().get(page * self.page_size()..).unwrap_or(&[])
    }

    // What programs can do

    /// Whether a good program begins in this page, which also has enough memory here.
    fn is_program(&self, first_page: usize) -> bool {
        match Program::open(self.from(first_page)) {
            Ok(program) => program.cells() + program.stack() <= self.cells,
            Err(_) => false,
        }
    }

    fn is_running(&self, file: File<F::Place>) -> bool {
        file.first_page() == usize::from(self.running)
    }

    /// `file.read("data", 3)`: a number, or 0 where nothing was written.
    pub fn read(&self, name: Name, index: i32) -> i32 {
        self.number(self.find(name), bytes_before(index)).unwrap_or(0) as i32
    }

    /// The number at this place of a file, if there is one.
    fn number(&self, file: File<F::Place>, at: usize) -> Option<u32> {
        match at + 4 <= file.length() {
            true => Some(self.word(file.first_page() * self.page_size() + at)),
            false => None,
        }
    }

    /// `file.write "data", 3, 21`. If the number is there already, this costs no flash.
    pub fn write(&mut self, name: Name, index: i32, value: i32) -> bool {
        let file = self.find(name);
        let place_of_value = bytes_before(index);
        let end = place_of_value + 4;
        if end > file.pages() * self.page_size() {
            return false;
        }
        if self.number(file, place_of_value) == Some(value as u32) {
            return true;
        }
        // The whole file once more, with this number in its place.
        let first_page = self.room(file.pages());
        if first_page == 0 {
            return false;
        }
        let length = file.length().max(end);
        let start = first_page * self.page_size();
        let mut at = 0;
        while at < length {
            let word = if at == place_of_value { value as u32 } else { self.number(file, at).unwrap_or(0) };
            self.flash.write(start + at, word);
            at += 4;
        }
        self.fill(start + at);
        self.finish(name, Place::new(first_page, file.pages(), length), NONE)
    }

    /// `file.create "data", 40`: allocate room for so many numbers. If there is such a file, it stays as it is.
    pub fn create(&mut self, name: Name, numbers: i32) -> bool {
        let pages = bytes_before(numbers).div_ceil(self.page_size());
        !self.find(name).exists() && self.finish(name, Place::new(self.room(pages), pages, 0), NONE)
    }

    /// `file.delete "data"`. A program that runs cannot be deleted.
    pub fn delete(&mut self, name: Name) -> bool {
        let file = self.find(name);
        file.exists() && !self.is_running(file) && self.change(file.entry, NONE, 0, Place::new(0, 0, 0))
    }

    // How files get into the flash

    /// Write a file, in place of an old one with this name. It gets so many pages, or more if its bytes need them.
    pub fn save(&mut self, name: Name, pages: usize, bytes: &[u8]) -> bool {
        let pages = pages.max(bytes.len().div_ceil(self.page_size()));
        let first_page = self.room(pages);
        if first_page == 0 {
            return false;
        }
        let mut position = first_page * self.page_size();
        for piece in bytes.chunks(4) {
            // The last piece may be shorter, and then the word ends like an empty flash.
            let mut word = [0xff; 4];
            word[..piece.len()].copy_from_slice(piece);
            self.flash.write(position, u32::from_le_bytes(word));
            position += 4;
        }
        self.fill(position);
        self.finish(name, Place::new(first_page, pages, bytes.len()), NONE)
    }

    /// All bytes of a new file are written: put it into the list. At the same moment the old file with this name
    /// disappears, and also the one with the entry `without`.
    fn finish(&mut self, name: Name, place: F::Place, without: usize) -> bool {
        let old = self.find(name);
        // An entry that is free has the name 0.
        let entry = if old.exists() { old.entry } else { self.find(0).entry };
        // The first page is 0 if there was no room.
        if place.first_page() == 0 || entry == NONE || self.is_running(old) {
            return false;
        }
        self.change(without, entry, name, place)
    }

    /// The first free place for so many pages, or 0 if there is none.
    fn room(&self, pages: usize) -> usize {
        let mut first = SUPERBLOCKS;
        let mut entry = HEAD;
        // Whenever a file is in the way, go on behind it and look through the whole list again.
        while self.is_entry(entry) {
            let file = self.file(entry);
            let behind = file.first_page() + file.pages();
            entry += self.entry_length();
            if file.first_page() < first + pages && first < behind {
                first = behind;
                entry = HEAD;
            }
        }
        if self.worn_out || pages == 0 || first + pages > self.pages().min(self.nowhere()) {
            return 0;
        }
        first
    }

    // The superblock

    /// A name with 8 bytes, and then the place: 4 bytes for small pages, and 8 for large ones.
    fn entry_length(&self) -> usize {
        if self.is_large() {
            16
        } else {
            12
        }
    }

    /// Whether a whole entry can stand here.
    fn is_entry(&self, entry: usize) -> bool {
        entry + self.entry_length() + CHECKSUM <= self.page_size()
    }

    /// The places of all entries.
    pub fn entries(&self) -> impl Iterator<Item = usize> + use<'_, F> {
        (HEAD..).step_by(self.entry_length()).take_while(|entry| self.is_entry(*entry))
    }

    /// The first bytes of a superblock. They also tell the PC what kind of flash this is.
    fn head(&self) -> u32 {
        SUPERBLOCK | (self.page_size() as u32 / 64) << 8 | (self.pages() as u32) << 16
    }

    /// The checksum of a superblock, if it is a good one.
    fn sum(&self, page: usize) -> Option<u32> {
        let start = page * self.page_size();
        let end = start + self.page_size() - CHECKSUM;
        let sum = checksum(self.flash.bytes().get(start..end)?);
        // `then_some` gives the sum if this is true, and otherwise nothing.
        (self.word(start) == self.head() && self.word(end) == sum).then_some(sum)
    }

    /// Four bytes of the superblock that counts.
    fn listed(&self, at: usize) -> u32 {
        self.word(usize::from(self.superblock) * self.page_size() + at)
    }

    /// The file with this entry.
    pub fn file(&self, entry: usize) -> File<F::Place> {
        let word = self.listed(entry + LETTERS) as usize;
        let place = if self.is_large() {
            Place::new(word & 0xffff, word >> 16, self.listed(entry + LETTERS + 4) as usize)
        } else {
            Place::new(word & 0xff, word >> 8 & 0xff, word >> 16)
        };
        File { entry, place }
    }

    /// The name of the file with this entry.
    pub fn name(&self, entry: usize) -> Name {
        Name::from(self.listed(entry + 4)) << 32 | Name::from(self.listed(entry))
    }

    pub fn find(&self, name: Name) -> File<F::Place> {
        let mut entry = HEAD;
        while self.is_entry(entry) {
            if self.name(entry) == name {
                return self.file(entry);
            }
            entry += self.entry_length();
        }
        File { entry: NONE, place: Place::new(0, 0, 0) }
    }

    /// Change the list in both superblocks: the entry `without` becomes empty, and `entry` gets a file.
    fn change(&mut self, without: usize, entry: usize, name: Name, place: F::Place) -> bool {
        // If the flash did not take the backup, the superblock is still there and the old files still count.
        self.write_superblock(without, entry, name, place) && self.write_superblock(NONE, NONE, 0, Place::new(0, 0, 0))
    }

    /// Write the one of the two that does not count now, and check it. Then it is the one that counts.
    fn write_superblock(&mut self, without: usize, entry: usize, name: Name, place: F::Place) -> bool {
        let page = usize::from(self.superblock == 0);
        let start = page * self.page_size();
        let end = self.page_size() - CHECKSUM;
        let mut sum = 0;
        let mut at = 0;
        while at < end {
            // Everything in it is made of words. `wrapping_sub` gives a very large number in front of the entry.
            let word = match at.wrapping_sub(entry) {
                _ if at == 0 => self.head(),
                0 => name as u32,
                4 => (name >> 32) as u32,
                8 if self.is_large() => (place.first_page() | place.pages() << 16) as u32,
                12 if self.is_large() => place.length() as u32,
                8 => (place.first_page() | place.pages() << 8 | place.length() << 16) as u32,
                _ if at.wrapping_sub(without) < self.entry_length() => 0,
                _ => self.listed(at),
            };
            sum = checksum_of_more(sum, &word.to_le_bytes());
            self.flash.write(start + at, word);
            at += 4;
        }
        self.flash.write(start + at, sum);
        // A page that has worn out may still have its old bytes, which look good as well.
        self.worn_out = self.sum(page) != Some(sum);
        if !self.worn_out {
            self.superblock = page as u16;
        }
        !self.worn_out
    }

    /// Fill up the last page.
    fn fill(&mut self, mut position: usize) {
        while position % self.page_size() != 0 {
            self.flash.write(position, 0xffff_ffff);
            position += 4;
        }
    }
}

/// The files know where the programs lie: their list says it.
impl<F: Flash> Store for Files<F> {
    /// A program that needs more memory than there is counts as not good.
    fn run(&mut self, name: Name) -> bool {
        let first_page = self.find(name).first_page();
        let good = self.is_program(first_page);
        if good {
            self.next = first_page as u16;
        }
        good
    }

    fn is_next(&self) -> bool {
        self.next != 0
    }

    fn take_next(&mut self) -> usize {
        self.running = self.next;
        self.next = 0;
        usize::from(self.running) * self.page_size()
    }

    fn call(&mut self, function: Function, arguments: &[i32], program: &Program) -> Option<i32> {
        // How many arguments there are is a part of the function's number, so there is always as much as each of them
        // needs. All of these functions begin with a file's name.
        let argument = |at: usize| arguments.get(at).copied().unwrap_or(0);
        let name_of = |text| name(program.text(text));
        let (file, first) = (name_of(argument(0)), argument(1));
        let done = match function {
            function::FILE_SIZE => return Some(self.find(file).length() as i32 / 4),
            function::FILE_READ => return Some(self.read(file, first)),
            function::RUN => self.run(file),
            function::FILE_WRITE => self.write(file, first, argument(2)),
            function::FILE_CREATE => self.create(file, first),
            function::FILE_DELETE => self.delete(file),
            function::FILE_UPDATE => self.update(file, name_of(first)),
            _ => return None,
        };
        Some(i32::from(done))
    }
}

/// The bytes in front of a number in its file. As an unsigned number, a negative index is far behind the end.
fn bytes_before(index: i32) -> usize {
    (index as u32 as usize).min(TOO_MANY) * 4
}
