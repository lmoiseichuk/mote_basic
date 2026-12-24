//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The program file: how a translated program travels over the radio and lies in flash.
//!
//! ```text
//!  0   1 byte   the letter m
//!  1   1        version of the bytecode: 1
//!  2   2        length of the whole file, checksum included
//!  4   2        cells of memory for variables and arrays
//!  6   1        cells for the stack: calculations, and procedures inside each other
//!  7   1        the table's line of the first device function
//!  8   1        the table's line of the first stub
//!  9   1        number of lines in the table
//! 10   2 each   the table: arrays, device functions, stubs
//!               the instructions
//!               the data values, written as number instructions, and one END
//!      4        checksum of everything before it (CRC-32)
//! ```
//!
//! Lines of the table have two bytes. An array takes two lines: its first cell, and how many it has. A
//! device function takes one: the module in the first byte, the shape in the second one. A stub takes
//! one: the answer of a device function that the hardware does not have. The first stub belongs to the
//! first function, and so on. Functions without a stub of their own come last, and answer 0.
//!
//! Every number is stored with its low byte first. A cell is one number of 32 bits.

use crate::function::Function;
use crate::instruction::{END, RESTORE};

/// The first byte of every program.
pub const LETTER: u8 = b'm';
/// The version of the bytecode that this crate understands.
pub const VERSION: u8 = 1;
/// Length of the fixed part at the beginning.
pub const HEADER: usize = 10;
/// Length of one line of the table.
pub const LINE: usize = 2;
/// How many lines it can have.
pub const LINES: usize = 255;
pub const CHECKSUM: usize = 4;

/// The second byte of a function's line: its number in the lower half, then three bits for the number
/// of its arguments, and the highest bit if it gives a value.
pub const ARGUMENTS_SHIFT: u8 = 4;
pub const GIVES_VALUE: u8 = 0x80;

/// Why some bytes are not a program this machine can run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fault {
    /// It does not begin like a program, for example because the flash is empty.
    NotAProgram,
    /// It was made for another machine. Holds the version it asks for.
    Version(u8),
    /// The end is missing.
    Incomplete,
    /// The bytes have changed on the way.
    Checksum,
}

/// What a program knows about one of its device functions.
pub struct Entry {
    pub function: Function,
    pub arguments: usize,
    pub gives_value: bool,
}

/// A program in memory or in flash.
///
/// It only borrows the bytes (`&'a [u8]`) and never copies them, so on a chip the program runs from
/// flash and takes no RAM.
#[derive(Clone, Copy)]
pub struct Program<'a> {
    bytes: &'a [u8],
}

impl<'a> Program<'a> {
    /// Check the bytes and take them as a program. There may be more bytes behind it: on a chip this
    /// is simply the whole region of flash that is reserved for the program.
    pub fn open(bytes: &'a [u8]) -> Result<Program<'a>, Fault> {
        let whole = Program { bytes };
        if whole.byte(0) != LETTER {
            return Err(Fault::NotAProgram);
        }
        if whole.byte(1) != VERSION {
            return Err(Fault::Version(whole.byte(1)));
        }
        let length = whole.word(2);
        if length < HEADER + CHECKSUM {
            return Err(Fault::Incomplete);
        }
        // `get` gives `None` when the range reaches beyond the bytes, so a program that was cut off
        // is found here.
        let program = match bytes.get(..length) {
            Some(bytes) => Program { bytes },
            None => return Err(Fault::Incomplete),
        };
        let checked = match bytes.get(..length - CHECKSUM) {
            Some(checked) => checked,
            None => return Err(Fault::Incomplete),
        };
        if checksum(checked) != program.identity() {
            return Err(Fault::Checksum);
        }
        Ok(program)
    }

    /// The length of the whole file.
    pub fn length(&self) -> usize {
        self.bytes.len()
    }

    /// The checksum, which also serves as the program's name: two programs that differ anywhere have
    /// different ones.
    pub fn identity(&self) -> u32 {
        self.long(self.bytes.len().saturating_sub(CHECKSUM)) as u32
    }

    /// Cells of memory for variables and arrays.
    pub fn cells(&self) -> usize {
        self.word(4)
    }

    /// Cells for the stack. If a procedure calls itself, this is enough for the first call, and
    /// the machine looks after the rest.
    pub fn stack(&self) -> usize {
        usize::from(self.byte(6))
    }

    /// Where the instructions begin.
    pub fn start(&self) -> usize {
        HEADER + usize::from(self.byte(9)) * LINE
    }

    /// Where the instructions end: at the data values, or at the checksum.
    ///
    /// A program with data values begins with a `RESTORE` to the first one.
    pub fn end(&self) -> usize {
        match self.byte(self.start()) {
            RESTORE => self.word(self.start() + 1),
            _ => self.bytes.len().saturating_sub(CHECKSUM),
        }
    }

    /// How many device functions the program uses.
    pub fn functions(&self) -> usize {
        usize::from(self.byte(8).saturating_sub(self.byte(7)))
    }

    /// One byte. Behind the end there is nothing but the instruction `END`, so a jump into nowhere
    /// ends the program and does no harm.
    pub fn byte(&self, position: usize) -> u8 {
        match self.bytes.get(position) {
            Some(byte) => *byte,
            None => END,
        }
    }

    /// Two bytes as a number without a sign, or 0 at the end of the file.
    pub fn word(&self, position: usize) -> usize {
        // Of the four bytes, `as u16` keeps the first two.
        usize::from(self.long(position) as u16)
    }

    /// Four bytes as a number with a sign, or 0 at the end of the file.
    ///
    /// The checksum lies behind the last instruction, so four bytes can be read even where only one
    /// belongs to an instruction.
    #[cfg_attr(not(feature = "fast"), inline(never))]
    pub fn long(&self, position: usize) -> i32 {
        // The pattern takes the four bytes apart, and the compiler knows that there are four.
        match self.bytes.get(position..position + 4) {
            Some(&[first, second, third, fourth]) => i32::from_le_bytes([first, second, third, fourth]),
            _ => 0,
        }
    }

    /// One line of the table.
    #[cfg_attr(not(feature = "fast"), inline(never))]
    fn line(&self, number: usize) -> usize {
        self.word(HEADER + number * LINE)
    }

    /// One of the device functions.
    pub fn function(&self, index: usize) -> Entry {
        let line = self.line(usize::from(self.byte(7)) + index);
        let [module, shape] = (line as u16).to_le_bytes();
        Entry {
            function: Function { module, number: shape & 0x0f },
            arguments: usize::from(shape >> ARGUMENTS_SHIFT & 0x07),
            gives_value: shape & GIVES_VALUE != 0,
        }
    }

    /// The answer of a device function that the hardware does not have.
    pub fn stub(&self, index: usize) -> i32 {
        let number = usize::from(self.byte(8)) + index;
        if number < usize::from(self.byte(9)) {
            // `as i16` takes the two bytes as a number with a sign.
            i32::from(self.line(number) as i16)
        } else {
            0
        }
    }

    /// The cell of an array's element. Outside the array this is a cell that does not exist.
    pub fn element(&self, array: usize, index: i32) -> usize {
        // Both lines of the array at once.
        let lines = self.long(HEADER + array * 2 * LINE) as u32;
        let (first, count) = (lines & 0xffff, lines >> 16);
        // As a number without a sign, a negative index is very large, so one comparison is enough.
        let index = index as u32;
        if index < count {
            (first + index) as usize
        } else {
            usize::MAX
        }
    }

    /// The letters of a text. A program gives a text to a device function as one number: the position
    /// of its first letter, and in the upper half its length.
    pub fn text(&self, text: i32) -> &'a [u8] {
        let start = usize::from(text as u16);
        let end = start + usize::from((text >> 16) as u8);
        match self.bytes.get(start..end) {
            Some(letters) => letters,
            None => &[],
        }
    }
}

/// The usual CRC-32, the one of zip files and Ethernet, calculated bit by bit. A table would be
/// faster and take 1 KB of flash.
pub fn checksum(bytes: &[u8]) -> u32 {
    let mut sum = u32::MAX;
    for byte in bytes {
        sum ^= u32::from(*byte);
        for _ in 0..8 {
            let lowest = sum & 1;
            sum >>= 1;
            if lowest != 0 {
                sum ^= 0xedb8_8320;
            }
        }
    }
    !sum
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    /// An empty program: only the fixed part and the checksum.
    fn smallest() -> Vec<u8> {
        let mut bytes = Vec::from([LETTER, VERSION, 14, 0, 0, 0, 0, 0, 0, 0]);
        bytes.extend(checksum(&bytes).to_le_bytes());
        bytes
    }

    #[test]
    fn the_checksum_is_the_usual_one() {
        // The test value every description of CRC-32 gives.
        assert_eq!(checksum(b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn a_program_opens_even_with_other_bytes_behind_it() {
        let mut bytes = smallest();
        assert!(Program::open(&bytes).is_ok());
        bytes.extend([0xff; 100]);
        match Program::open(&bytes) {
            Ok(program) => assert_eq!(program.length(), 14),
            Err(fault) => panic!("{fault:?}"),
        }
    }

    /// Nothing that a program reads behind its end can do harm: numbers are 0, instructions are `END`,
    /// and a text is empty.
    #[test]
    fn behind_the_end() {
        let bytes = smallest();
        let program = Program { bytes: &bytes };
        for position in [bytes.len(), bytes.len() + 1, 0xffff] {
            assert_eq!((program.byte(position), program.word(position), program.long(position)), (END, 0, 0));
            assert_eq!(program.text((1 << 16 | position) as i32), b"");
        }
        // Three of the four bytes are still there, and the number is 0 all the same.
        assert_eq!(program.long(bytes.len() - 3), 0);
    }

    #[test]
    fn damage_is_found() {
        let good = smallest();
        // `.err()` keeps only the error, which can be compared; a `Program` cannot.
        assert_eq!(Program::open(&[0xff; 64]).err(), Some(Fault::NotAProgram));
        assert_eq!(Program::open(&[]).err(), Some(Fault::NotAProgram));
        assert_eq!(Program::open(&good[..12]).err(), Some(Fault::Incomplete));
        let mut other = good.clone();
        other[0] = b'M';
        assert_eq!(Program::open(&other).err(), Some(Fault::NotAProgram));
        let mut newer = good.clone();
        newer[1] = 2;
        assert_eq!(Program::open(&newer).err(), Some(Fault::Version(2)));
        // Any other length than the right one, also one that is too short for a header.
        for length in 0..=100 {
            let mut wrong = good.clone();
            wrong.extend([0; 100]);
            wrong[2] = length;
            assert_eq!(Program::open(&wrong).is_ok(), usize::from(length) == good.len(), "{length} bytes");
        }
        // A length that has no room for the fixed part.
        for length in 0..14 {
            let mut wrong = good.clone();
            wrong[2] = length;
            assert_eq!(Program::open(&wrong).err(), Some(Fault::Incomplete), "{length} bytes");
        }
        // One wrong bit anywhere behind the length.
        for index in 4..good.len() {
            let mut wrong = good.clone();
            wrong[index] ^= 0x10;
            assert_eq!(Program::open(&wrong).err(), Some(Fault::Checksum), "byte {index}");
        }
    }

    /// One array, two functions, and the first of them has a stub.
    #[test]
    fn the_table() {
        let mut bytes = Vec::from([LETTER, VERSION, 24, 0, 9, 0, 5, 2, 4, 5]);
        bytes.extend([4, 0, 5, 0]); // the array: five cells from cell 4 on
        bytes.extend([3, 0x90, 5, 0x2f]); // number 0 of module 3 with a value, number 15 of module 5
        bytes.extend((-2_i16).to_le_bytes());
        bytes.extend(checksum(&bytes).to_le_bytes());
        let program = match Program::open(&bytes) {
            Ok(program) => program,
            Err(fault) => panic!("{fault:?}"),
        };
        assert_eq!((program.cells(), program.stack(), program.functions()), (9, 5, 2));
        assert_eq!((program.start(), program.end()), (20, 20));
        let entry = program.function(0);
        assert_eq!((entry.function.module, entry.function.number), (3, 0));
        assert_eq!((entry.arguments, entry.gives_value), (1, true));
        let entry = program.function(1);
        assert_eq!((entry.function.module, entry.function.number), (5, 15));
        assert_eq!((entry.arguments, entry.gives_value), (2, false));
        assert_eq!((program.stub(0), program.stub(1), program.stub(200)), (-2, 0, 0));
        // The first and the last element, and four indexes outside.
        assert_eq!((program.element(0, 0), program.element(0, 4)), (4, 8));
        for index in [-1, 5, i32::MIN, i32::MAX] {
            assert_eq!(program.element(0, index), usize::MAX, "{index}");
        }
    }
}
