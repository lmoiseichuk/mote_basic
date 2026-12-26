//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The flash of a chip, played by the PC. The power can fail while it is written.

use mote_modules::esp32::FILES_AT;
use mote_modules::files::Flash;

/// What a chip gives to the programs and their files: what `--chip` chooses, and what `mote chips` shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Chip {
    pub name: &'static str,
    /// Bytes that are erased and written at once.
    pub page_size: usize,
    /// All bytes that belong to the files, and where they begin in the whole flash.
    pub size: usize,
    pub files_at: usize,
    /// Whether they begin with the next page behind the firmware. Then the two numbers above are only an example, for a
    /// firmware of 8 KB. Otherwise the files always begin at the same place, and `size` is that of a flash with 4 MB.
    pub is_behind_firmware: bool,
    /// The memory for the numbers of a program, four bytes each.
    pub numbers: usize,
}

/// The chips that have a firmware. A test compares this list with `ports`.
pub const CHIPS: &[Chip] = &[
    Chip { name: "ch32v002", page_size: 256, size: 0x2000, files_at: 0x2000, is_behind_firmware: true, numbers: 704 },
    Chip { name: "ch32v003", page_size: 64, size: 0x2000, files_at: 0x2000, is_behind_firmware: true, numbers: 320 },
    Chip { name: "ch32v006", page_size: 256, size: 0xd800, files_at: 0x2000, is_behind_firmware: true, numbers: 1728 },
    Chip { name: "ch32x035", page_size: 256, size: 0xd800, files_at: 0x2000, is_behind_firmware: true, numbers: 4096 },
    Chip {
        name: "esp32c6",
        page_size: 4096,
        size: (4 << 20) - FILES_AT,
        files_at: FILES_AT,
        is_behind_firmware: false,
        numbers: 32_768,
    },
];

/// A firmware has to leave so much for a program. The linker refuses it otherwise.
const LEAST: usize = 1024;

impl Chip {
    /// Whether this chip has the same flash as the other one. Then nothing in the files tells which of them it is.
    pub fn is_like(self, other: Chip) -> bool {
        (self.page_size, self.end()) == (other.page_size, other.end())
    }

    /// Where the files end. For most chips this is the end of the flash.
    pub fn end(self) -> usize {
        self.files_at + self.size
    }

    /// The same chip if so many bytes belong to the files. `None` if this cannot be.
    pub fn with_size(self, size: usize) -> Option<Chip> {
        if self.is_behind_firmware {
            let is_right = size % self.page_size == 0 && (LEAST..self.end()).contains(&size);
            // `then` calculates this only if it is right, and `then_some` would always do it.
            is_right.then(|| Chip { size, files_at: self.end() - size, ..self })
        } else {
            // From 1 MB to 16 MB, always twice as much.
            let whole = self.files_at + size;
            (whole.is_power_of_two() && (1 << 20..=16 << 20).contains(&whole)).then_some(Chip { size, ..self })
        }
    }

    /// The same chip with a firmware of this length. `None` if that leaves too little for the files.
    ///
    /// firmware.x in ports/ch32 calculates the same place for the firmware.
    pub fn with_firmware(self, length: usize) -> Option<Chip> {
        match self.is_behind_firmware {
            true => self.with_size(self.end().checked_sub(length.next_multiple_of(self.page_size))?),
            false => Some(self),
        }
    }
}

/// What a page is after it was erased, on most chips.
const ERASED: u8 = 0xff;

#[derive(Clone)]
pub struct Memory {
    pub chip: Chip,
    bytes: Vec<u8>,
    /// The words that have come for the page that is written now.
    loaded: Vec<u8>,
    /// How often each page was erased. A page does not live for ever.
    pub erased: Vec<u32>,
    /// How many more times the flash can erase or write a page until the power fails. `None` is a good battery.
    power: Option<u32>,
    /// A page that has worn out: nothing can be written there any more.
    pub worn_out: Option<usize>,
    /// For what is left in a page when the power fails.
    random: u32,
}

impl Memory {
    /// The flash of a new chip.
    pub fn new(chip: Chip) -> Memory {
        Memory::with(chip, vec![ERASED; chip.size])
    }

    /// The flash of a sensor, read from a file.
    pub fn with(chip: Chip, bytes: Vec<u8>) -> Memory {
        let erased = vec![0; chip.size / chip.page_size];
        Memory { chip, bytes, loaded: Vec::new(), erased, power: None, worn_out: None, random: 1 }
    }

    /// The same flash, and the power fails after so many steps, or not at all.
    pub fn with_power(self, power: Option<u32>) -> Memory {
        Memory { power, ..self }
    }

    pub fn has_failed(&self) -> bool {
        self.power == Some(0)
    }

    /// One step of the flash. Gives true if the power fails just now.
    fn fails(&mut self) -> bool {
        match &mut self.power {
            Some(steps) => {
                *steps -= 1;
                *steps == 0
            }
            None => false,
        }
    }

    /// The generator of George Marsaglia, as in the tests.
    fn random(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random
    }

    /// What a page looks like if the power fails while it changes: some bits are the old ones and some the new ones.
    fn half(&mut self, start: usize, new: &[u8]) {
        for (index, byte) in new.iter().enumerate() {
            let mask = self.random() as u8;
            let old = self.bytes[start + index];
            self.bytes[start + index] = old & mask | byte & !mask;
        }
    }
}

impl Flash for Memory {
    /// The PC plays small and large pages, and this is enough for both.
    type Place = u64;

    fn page_size(&self) -> usize {
        self.chip.page_size
    }

    fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    fn write(&mut self, position: usize, word: u32) {
        // Without power nothing happens any more.
        let page_size = self.chip.page_size;
        if self.has_failed() || self.worn_out == Some(position / page_size) {
            return;
        }
        let start = position / page_size * page_size;
        if position == start {
            self.loaded.clear();
            self.erased[start / page_size] += 1;
            let empty = vec![ERASED; page_size];
            if self.fails() {
                return self.half(start, &empty);
            }
            self.bytes[start..start + page_size].copy_from_slice(&empty);
        }
        assert_eq!(self.loaded.len(), position - start, "the words of a page have to come one after the other");
        self.loaded.extend(word.to_le_bytes());
        if self.loaded.len() == page_size {
            let loaded = std::mem::take(&mut self.loaded);
            if self.fails() {
                return self.half(start, &loaded);
            }
            self.bytes[start..start + page_size].copy_from_slice(&loaded);
        }
    }
}
