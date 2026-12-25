//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The program file: how a translated program travels over the radio and lies in flash.
//!
//! ```text
//!  0   1 byte   a1: the upper half says that this is a program, the lower half is the version of the bytecode
//!  1   2        length of the whole file, checksum included
//!  3   1        cells for the stack: calculations, and procedures inside each other
//!  4   1        the number of arrays in the lower half, the number of stubs in the upper half
//!  5   2        cells of memory for variables
//!  7   2 each   the arrays: the first cell behind each one
//!      3 each   the stubs: a device function, and in two bytes its answer when the hardware does not have it
//!               the instructions
//!               the data values, written as number instructions, and one END
//!      4        checksum of everything before it (CRC-32)
//! ```
//!
//! In memory the first array stands behind the variables, and every other one behind the array before it. So two
//! numbers side by side are the bounds of an array. A missing function without a stub answers 0.
//!
//! Every number is stored with its low byte first. A cell is one number of 32 bits.

use crate::function::Function;
use crate::instruction::{END, RESTORE};

/// The version of the bytecode that this crate understands.
pub const VERSION: u8 = 1;
/// The first byte of every program. The flash of no chip is empty with this number.
pub const FIRST: u8 = PROGRAM | VERSION;
const PROGRAM: u8 = 0xa0;
/// Length of the fixed part at the beginning.
pub const HEADER: usize = 7;
/// Where the cells for variables stand, and behind them the ends of the arrays.
const BOUNDS: usize = 5;
/// Lengths of what stands there for one array and for one stub, and how many of each there can be.
pub const ARRAY: usize = 2;
pub const STUB: usize = 3;
pub const ARRAYS: usize = 15;
pub const STUBS: usize = 15;
pub const CHECKSUM: usize = 4;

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
        let first = whole.byte(0);
        if first & 0xf0 != PROGRAM {
            return Err(Fault::NotAProgram);
        }
        if first != FIRST {
            return Err(Fault::Version(first & 0x0f));
        }
        let length = whole.word(1);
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

    /// The whole file.
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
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

    /// Cells of memory for variables and arrays: up to the end of the last array.
    pub fn cells(&self) -> usize {
        self.word(BOUNDS + self.arrays() * ARRAY)
    }

    fn arrays(&self) -> usize {
        usize::from(self.byte(4) & 0x0f)
    }

    fn stubs(&self) -> usize {
        usize::from(self.byte(4) >> 4)
    }

    /// Cells for the stack. If a procedure calls itself, this is enough for the first call, and
    /// the machine looks after the rest.
    pub fn stack(&self) -> usize {
        usize::from(self.byte(3))
    }

    /// Where the instructions begin.
    pub fn start(&self) -> usize {
        HEADER + self.arrays() * ARRAY + self.stubs() * STUB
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
    pub fn long(&self, position: usize) -> i32 {
        long(self.bytes, position)
    }

    /// The answer of a device function that the hardware does not have.
    pub fn stub(&self, function: Function) -> i32 {
        // From the last one to the first one: they stand right in front of the instructions.
        let mut position = self.start();
        for _ in 0..self.stubs() {
            position -= STUB;
            // The function and its answer at once. The lowest byte is the function.
            let stub = self.long(position);
            if stub as u8 == function {
                // The two bytes above it, as a number with a sign: up to the upper end, and back.
                return stub << 8 >> 16;
            }
        }
        0
    }

    /// The cell of an array's element. Outside the array this is a cell that does not exist.
    pub fn element(&self, array: usize, index: i32) -> usize {
        // Both bounds at once: its first cell, and the first one behind it.
        let bounds = self.long(BOUNDS + array * ARRAY) as u32;
        let (first, end) = (bounds & 0xffff, bounds >> 16);
        // `wrapping_add` goes round, so a negative index leads below the array or far above it.
        let cell = first.wrapping_add(index as u32);
        // Only in a damaged program an array ends before it begins, and then no cell is inside.
        if (first..end).contains(&cell) {
            cell as usize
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

/// Four bytes as a number with a sign, or 0 where there are not so many any more.
#[cfg_attr(not(feature = "fast"), inline(never))]
pub fn long(bytes: &[u8], position: usize) -> i32 {
    // The pattern takes the four bytes apart, and the compiler knows that there are four.
    match bytes.get(position..position + 4) {
        Some(&[first, second, third, fourth]) => i32::from_le_bytes([first, second, third, fourth]),
        _ => 0,
    }
}

/// The usual CRC-32, the one of zip files and Ethernet, calculated bit by bit. A table would be
/// faster and take 1 KB of flash.
pub fn checksum(bytes: &[u8]) -> u32 {
    checksum_of_more(0, bytes)
}

/// Go on with a checksum: `sum` is the one of everything before these bytes, or 0 at the beginning.
pub fn checksum_of_more(sum: u32, bytes: &[u8]) -> u32 {
    let mut sum = !sum;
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
    use crate::function::{ADC_READ, PIN_READ};
    use std::vec::Vec;

    /// An empty program: only the fixed part and the checksum.
    fn smallest() -> Vec<u8> {
        let mut bytes = Vec::from([FIRST, 11, 0, 0, 0, 0, 0]);
        bytes.extend(checksum(&bytes).to_le_bytes());
        bytes
    }

    #[test]
    fn the_checksum_is_the_usual_one() {
        // The test value every description of CRC-32 gives.
        assert_eq!(checksum(b"123456789"), 0xcbf4_3926);
        assert_eq!(checksum_of_more(checksum(b"1234"), b"56789"), 0xcbf4_3926);
    }

    #[test]
    fn a_program_opens_even_with_other_bytes_behind_it() {
        let mut bytes = smallest();
        assert!(Program::open(&bytes).is_ok());
        bytes.extend([0xff; 100]);
        match Program::open(&bytes) {
            Ok(program) => assert_eq!(program.length(), 11),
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
        assert_eq!(Program::open(&good[..8]).err(), Some(Fault::Incomplete));
        let mut other = good.clone();
        other[0] = b'M';
        assert_eq!(Program::open(&other).err(), Some(Fault::NotAProgram));
        let mut newer = good.clone();
        newer[0] = PROGRAM | 2;
        assert_eq!(Program::open(&newer).err(), Some(Fault::Version(2)));
        // Any other length than the right one, also one that is too short for a header.
        for length in 0..=100 {
            let mut wrong = good.clone();
            wrong.extend([0; 100]);
            wrong[1] = length;
            assert_eq!(Program::open(&wrong).is_ok(), usize::from(length) == good.len(), "{length} bytes");
        }
        // A length that has no room for the fixed part.
        for length in 0..11 {
            let mut wrong = good.clone();
            wrong[1] = length;
            assert_eq!(Program::open(&wrong).err(), Some(Fault::Incomplete), "{length} bytes");
        }
        // One wrong bit anywhere behind the length.
        for index in 3..good.len() {
            let mut wrong = good.clone();
            wrong[index] ^= 0x10;
            assert_eq!(Program::open(&wrong).err(), Some(Fault::Checksum), "byte {index}");
        }
    }

    /// Two arrays and one stub.
    #[test]
    fn arrays_and_stubs() {
        let mut bytes = Vec::from([FIRST, 21, 0, 5, 0x22, 4, 0]);
        bytes.extend([9, 0, 9, 1]); // five elements, and 256
        bytes.extend([PIN_READ, 1, 0]);
        bytes.extend([ADC_READ, 0xfe, 0xff]); // -2 without an ADC
        bytes.extend(checksum(&bytes).to_le_bytes());
        let program = match Program::open(&bytes) {
            Ok(program) => program,
            Err(fault) => panic!("{fault:?}"),
        };
        assert_eq!((program.cells(), program.stack()), (4 + 5 + 256, 5));
        assert_eq!((program.start(), program.end()), (17, 17));
        assert_eq!((program.stub(ADC_READ), program.stub(PIN_READ), program.stub(200)), (-2, 1, 0));
        // The first and the last element of both arrays.
        assert_eq!((program.element(0, 0), program.element(0, 4)), (4, 8));
        assert_eq!((program.element(1, 0), program.element(1, 255)), (9, 264));
        for index in [-1, 5, i32::MIN, i32::MAX] {
            assert_eq!(program.element(0, index), usize::MAX, "{index}");
        }
    }
}
