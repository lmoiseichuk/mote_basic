//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The instructions of the bytecode, version 1.
//!
//! **These numbers are final once the first sensor is deployed.** An interpreter in the field stays
//! as it is for years, so nothing here may be renumbered or change its meaning. Whatever is new
//! later becomes a device function (see [`crate::function`]), which an older sensor answers with the
//! program's stub.
//!
//! The machine calculates on a stack: an instruction takes its values from the top and puts its
//! result back there. `a + 1` is "load a", "number 1", "add". The stack is empty between two BASIC
//! statements, so a `goto` may jump anywhere without leaving anything behind.
//!
//! # What programs use most takes one byte
//!
//! - **00 to 2f** are the instructions themselves. Some of them have more bytes behind them, the low one first.
//!   Those from [`TEXT`] to [`ELEMENT`] have an *operand* there, a number from 0 to 255 such as the place of a
//!   variable.
//! - **30 to a7** are fifteen rows of eight bytes. Each row is an instruction together with a small operand:
//!   `35` is "number 5". See [`from_row`].
//! - **a8 to ff** are eleven more rows. Here every byte is two instructions, which follow each other in nearly all
//!   programs: `c2` is "load variable 2, number 1". See [`both`].
//!
//! The rows were chosen by counting: they are those that make the examples and the benchmarks shortest.
//!
//! # Order
//!
//! The numbers are arranged so that the interpreter stays small. All that take something from the stack come from
//! [`STORE`] on, and all calculations with two values from [`ADD`] on. The jumps begin at a multiple of four, and the
//! last two bits say how the distance is written: see [`JUMP`].

/// The program is over.
pub const END: u8 = 0x00;
/// Give the next value of the `data` lines, or 0 after the last one.
pub const READ: u8 = 0x01;
/// `return`. Without a `gosub` it does nothing.
pub const RETURN: u8 = 0x02;
/// Leave a `sub`.
pub const LEAVE: u8 = 0x03;
// 04 is free.

/// Give the number of 2 bytes that follows, from -32768 to 32767.
pub const NUMBER_SHORT: u8 = 0x05;
/// Give the number of 4 bytes that follows.
pub const NUMBER_LONG: u8 = 0x06;
/// Go on reading at another `data` value. Behind it: its position in the program, 2 bytes. A program
/// that reads begins with this, because only then the machine knows where its values are.
pub const RESTORE: u8 = 0x07;

/// Jump forward. Behind it: the distance, 1 byte from 0 to 255. A distance counts from the end of the jump.
///
/// The other jumps have the same three forms, in the same order.
pub const JUMP: u8 = 0x08;
/// Jump back. Behind it: 1 byte, which is the distance and 256. So 255 goes back by one byte, and 0 by 256.
pub const JUMP_BACK: u8 = 0x09;
/// Jump anywhere. Behind it: the distance, 2 bytes from -32768 to 32767.
pub const JUMP_LONG: u8 = 0x0a;
/// `gosub`. Behind it: the distance, 2 bytes. It has no other form.
pub const GOSUB: u8 = 0x0b;
/// Call a procedure. The arguments are on the stack. The procedure begins with two bytes about its size,
/// see [`Size`].
pub const CALL: u8 = 0x0c;
pub const CALL_BACK: u8 = 0x0d;
pub const CALL_LONG: u8 = 0x0e;

// ---- With an operand from 0 to 255 ----

/// Give the text that follows, and skip it. The operand is its length.
pub const TEXT: u8 = 0x0f;
/// Give the operand times 100. People like round numbers.
pub const HUNDREDS: u8 = 0x10;
/// Call the device function with this number. It takes as many values as its number says.
pub const DEVICE: u8 = 0x11;
/// Give the number in a place.
pub const LOAD: u8 = 0x12;

// From here on, every instruction takes a value from the stack.

/// Store the value in a place.
pub const STORE: u8 = 0x13;
/// Add the value to a place.
pub const ADD_TO: u8 = 0x14;
/// The end of a `for` loop: add 1 to a place, and jump back while it is not above the value. Behind it: 1 byte
/// for the distance, as in [`JUMP_BACK`].
pub const NEXT: u8 = 0x15;
/// An element of an array. The value is its index, and the operand is twice the array's number. If one
/// is added to that, the element gets the next value from the stack. Otherwise it is given.
pub const ELEMENT: u8 = 0x16;

// ---- With one value, and without such an operand ----

/// Leave a `function` with this value.
pub const LEAVE_WITH_VALUE: u8 = 0x17;
/// Jump if the value is 0, which is "false".
pub const JUMP_ZERO: u8 = 0x18;
pub const JUMP_ZERO_BACK: u8 = 0x19;
pub const JUMP_ZERO_LONG: u8 = 0x1a;
pub const ABSOLUTE: u8 = 0x1b;
/// Jump if the value is not 0.
pub const JUMP_NOT_ZERO: u8 = 0x1c;
pub const JUMP_NOT_ZERO_BACK: u8 = 0x1d;
pub const JUMP_NOT_ZERO_LONG: u8 = 0x1e;
pub const SIGN: u8 = 0x1f;
pub const NOT: u8 = 0x20;
pub const NEGATIVE: u8 = 0x21;

// ---- With two values: the right one is on top ----

pub const ADD: u8 = 0x22;
pub const SUBTRACT: u8 = 0x23;
pub const MULTIPLY: u8 = 0x24;
pub const DIVIDE: u8 = 0x25;
pub const REMAINDER: u8 = 0x26;
pub const XOR: u8 = 0x27;
pub const AND: u8 = 0x28;
/// The comparisons. The lower three bits say when one is true: 1 if the left value is less than the
/// right one, 2 if they are equal, 4 if it is greater. True is -1, and false is 0.
pub const LESS: u8 = 0x28 + 1;
pub const EQUAL: u8 = 0x28 + 2;
pub const LESS_OR_EQUAL: u8 = 0x28 + 3;
pub const GREATER: u8 = 0x28 + 4;
pub const NOT_EQUAL: u8 = 0x28 + 5;
pub const GREATER_OR_EQUAL: u8 = 0x28 + 6;
pub const OR: u8 = 0x28 + 7;

// ---- The rows ----

/// The first byte that belongs to a row.
pub const ROWS: u8 = 0x30;
/// The first byte that stands for two instructions,
pub const PAIRS: u8 = 0xa8;
/// and the first one of those in which the lower three bits belong to the second instruction.
const SECOND: u8 = 0xd8;

/// Give the operand itself. This instruction and the next one only exist in the rows, so they have the number of
/// their first byte there.
pub const NUMBER: u8 = 0x30;
/// Give a number from 0 to 2047. Its upper three bits are the operand, and the other eight are in the byte behind it.
pub const NUMBER_WIDE: u8 = 0x40;

/// All rows. For a single instruction: which one, and the operand of the first byte. For two of them: both, as the
/// bytes from 00 to a7 that they would be alone.
static TABLE: [[u8; 2]; 26] = [
    [NUMBER, 0],      // 30: 0 to 7
    [NUMBER, 8],      // 38: 8 to 15
    [NUMBER_WIDE, 0], // 40: 0 to 2047
    [HUNDREDS, 1],    // 48: 100 to 800
    [HUNDREDS, 9],    // 50: 900 to 1600
    [TEXT, 3],        // 58: 3 to 10 letters
    [LOAD, 0],        // 60
    [LOAD, 8],        // 68
    [DEVICE, 0],      // 70
    [DEVICE, 8],      // 78
    [STORE, 0],       // 80
    [STORE, 8],       // 88
    [ADD_TO, 0],      // 90
    [ELEMENT, 0],     // 98: arrays 0 to 3
    [NEXT, 0],        // a0
    // The lower three bits belong to the first instruction.
    [0x60, 0x70],     // a8: load 0 to 7, radio.send
    [0x60, 0x98],     // b0: load 0 to 7, load an element of array 0
    [0x60, 0x30],     // b8: load 0 to 7, number 0
    [0x60, 0x31],     // c0: load 0 to 7, number 1
    [0x30, 0x74],     // c8: number 0 to 7, adc.read
    [AND, JUMP_ZERO], // d0: one of the instructions from `AND` to `OR`, jump if that is false
    // And here to the second one.
    [0x30, 0x80], // d8: number 0, store in 0 to 7
    [0x30, 0x88], // e0: number 0, store in 8 to 15
    [0x31, 0x80], // e8: number 1, store in 0 to 7
    [0x31, 0x90], // f0: number 1, add to 0 to 7
    [0x40, 0x70], // f8: number 0 to 255, device function 0 to 7
];

/// The instruction and the operand of a byte from [`ROWS`] on that stands for one instruction.
pub fn from_row(byte: u8) -> (u8, u8) {
    let [instruction, first] = TABLE[usize::from((byte - ROWS) / 8)];
    (instruction, first + byte % 8)
}

/// The byte that stands for an instruction with this operand, if there is one. Only the translator asks for it, so it
/// may take its time.
pub fn to_row(instruction: u8, operand: u8) -> Option<u8> {
    (ROWS..PAIRS).find(|byte| from_row(*byte) == (instruction, operand))
}

/// The two instructions of a byte from [`PAIRS`] on. The bytes that belong behind them stand behind this one, in the
/// same order.
pub fn both(byte: u8) -> [u8; 2] {
    let [first, second] = TABLE[usize::from((byte - ROWS) / 8)];
    let bits = byte % 8;
    if byte < SECOND {
        [first | bits, second]
    } else {
        [first, second | bits]
    }
}

/// The byte that stands for these two instructions, if there is one.
pub fn pair(first: u8, second: u8) -> Option<u8> {
    (PAIRS..=255).find(|byte| both(*byte) == [first, second])
}

/// How many bytes follow an instruction and its operand. For a [`TEXT`] the letters come on top.
pub fn bytes_behind(instruction: u8) -> usize {
    match instruction {
        JUMP | JUMP_BACK | CALL | CALL_BACK | NEXT | NUMBER_WIDE => 1,
        JUMP_ZERO | JUMP_ZERO_BACK | JUMP_NOT_ZERO | JUMP_NOT_ZERO_BACK => 1,
        JUMP_LONG | CALL_LONG | GOSUB | JUMP_ZERO_LONG | JUMP_NOT_ZERO_LONG => 2,
        NUMBER_SHORT | RESTORE => 2,
        NUMBER_LONG => 4,
        _ => 0,
    }
}

// ---- Places ----

/// How many variables a program can have, and how many slots a procedure.
///
/// A *place* is a number from 0 to 255 that names one of them. Every fourth place, beginning with 3, is
/// a slot of the procedure that is running: its arguments come first, and then its own variables. All
/// others are variables of the program. So a single byte reaches 12 variables and 4 slots.
pub const VARIABLES: usize = 192;
pub const SLOTS: usize = 64;

/// The place of one of the program's variables.
pub fn place_of_variable(number: usize) -> usize {
    number + number / 3
}

/// The place of one of the running procedure's slots.
pub fn place_of_slot(number: usize) -> usize {
    4 * number + 3
}

// ---- Procedures ----

/// The two bytes at the beginning of a procedure.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Size {
    /// Up to 15.
    pub arguments: usize,
    /// Its own variables, without the arguments: up to 63. The translator allows so many together with the arguments,
    /// because there are only 64 slots.
    pub own: usize,
    /// The cells its calculations need: up to 31.
    pub depth: usize,
    pub gives_value: bool,
}

impl Size {
    /// The most of each. A larger number does not fit into its bits.
    pub const LIMITS: Size = Size { arguments: 15, own: 63, depth: 31, gives_value: true };

    /// Bits 0 to 3 are the arguments, 4 to 9 the own variables, 10 to 14 the depth, and 15 says that it gives a value.
    pub fn new(bytes: i32) -> Size {
        Size {
            arguments: (bytes & 15) as usize,
            own: (bytes >> 4 & 63) as usize,
            depth: (bytes >> 10 & 31) as usize,
            gives_value: bytes >> 15 & 1 != 0,
        }
    }

    pub fn bytes(self) -> [u8; 2] {
        let bits = self.arguments | self.own << 4 | self.depth << 10 | usize::from(self.gives_value) << 15;
        (bits as u16).to_le_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows fill all bytes, and nothing stands in two of them. The two halves of a pair are single instructions.
    #[test]
    fn every_byte_has_one_meaning() {
        let mut seen = std::vec::Vec::new();
        for byte in ROWS..PAIRS {
            let meaning = from_row(byte);
            assert!(!seen.contains(&meaning), "{byte:02x}");
            assert_eq!(to_row(meaning.0, meaning.1), Some(byte));
            seen.push(meaning);
        }
        for byte in PAIRS..=255 {
            let [first, second] = both(byte);
            assert!(first < PAIRS && second < PAIRS, "{byte:02x}");
            assert_eq!(pair(first, second), Some(byte));
        }
        assert_eq!(usize::from(PAIRS - ROWS) / 8 + usize::from(255 - PAIRS + 1) / 8, TABLE.len());
        // The examples from the top of this file.
        assert_eq!(from_row(0x35), (NUMBER, 5));
        assert_eq!(both(0xc2).map(from_row), [(LOAD, 2), (NUMBER, 1)]);
    }

    /// Every place belongs to one variable or to one slot.
    #[test]
    fn every_place_is_used_once() {
        let mut places: std::vec::Vec<usize> = (0..VARIABLES).map(place_of_variable).collect();
        places.extend((0..SLOTS).map(place_of_slot));
        places.sort_unstable();
        assert!(places.into_iter().eq(0..256));
    }

    #[test]
    fn the_size_of_a_procedure_goes_both_ways() {
        for size in [Size::LIMITS, Size { arguments: 2, own: 0, depth: 5, gives_value: false }] {
            // The interpreter reads the two bytes as a number with a sign.
            let bytes = i32::from(i16::from_le_bytes(size.bytes()));
            assert_eq!(Size::new(bytes), size);
        }
    }
}
