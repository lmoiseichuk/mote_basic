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
//! # Two forms
//!
//! Small numbers, the first few variables and jumps over a few bytes are by far the most frequent.
//! So the instructions from [`NEXT_PLACE`] to [`DEVICE`] have an operand from 0 to 255, and nearly all
//! of them have two forms:
//!
//! - **long**: the instruction in one byte, the operand in the next one. `11 2a` is "number 42".
//! - **short**: both in one byte, if the operand is below 16. `95` is "number 5". The lower half is the
//!   operand, and the upper half is the instruction less 8: see [`to_short`] and [`from_short`].
//!
//! All other instructions are one byte, and some have more bytes behind it, the low one first. A jump's
//! distance counts from the end of the jump instruction.
//!
//! # Order
//!
//! The numbers are arranged so that the interpreter stays small: first the instructions that take
//! nothing from the stack, then, from [`STORE`] on, those that take one value, then those that take two.

/// The program is over.
pub const END: u8 = 0x00;
/// Give the next value of the `data` lines, or 0 after the last one.
pub const READ: u8 = 0x01;
/// Jump. Behind it: the distance, 1 byte from -128 to 127.
pub const JUMP: u8 = 0x02;
/// The same with 2 bytes. All jumps with 2 bytes have odd numbers, and the others have even ones.
pub const JUMP_LONG: u8 = 0x03;
/// Give the number of 2 bytes that follows.
pub const NUMBER_SHORT: u8 = 0x04;
/// Give the number of 4 bytes that follows.
pub const NUMBER_LONG: u8 = 0x05;
/// `gosub`. Behind it: the distance, 2 bytes.
pub const GOSUB: u8 = 0x06;
/// `return`. Without a `gosub` it does nothing.
pub const RETURN: u8 = 0x07;
/// Call a procedure. Behind it: the distance, 2 bytes. The arguments are on the stack. The procedure
/// begins with three bytes: the number of its arguments (and [`GIVES_VALUE`] for a function), the
/// number of its own variables, and the cells its calculations need.
pub const CALL: u8 = 0x08;
/// Leave a `sub`.
pub const LEAVE: u8 = 0x09;
/// Go on reading at another `data` value. Behind it: its position in the program, 2 bytes. A program
/// that reads begins with this, because only then the machine knows where its values are.
pub const RESTORE: u8 = 0x0a;

// ---- With an operand from 0 to 255 ----

/// The end of a `for` loop: add 1 to a place, and jump back while it is not above the limit. Behind
/// it: the limit's place, and how many bytes to jump back. This one has only the long form.
pub const NEXT_PLACE: u8 = 0x0b;
/// The same with a limit from -128 to 127 instead of the limit's place.
pub const NEXT_NUMBER: u8 = 0x0c;
/// Add to a place. Behind it: the number to add, from -128 to 127.
pub const INCREASE: u8 = 0x0d;
/// Add 1 to a place.
pub const ADD_ONE: u8 = 0x0e;
/// Store 0 in a place.
pub const CLEAR: u8 = 0x0f;
/// Give the number in a place.
pub const LOAD: u8 = 0x10;
/// Give the operand itself.
pub const NUMBER: u8 = 0x11;
/// Give the operand times 100. People like round numbers.
pub const HUNDREDS: u8 = 0x12;
/// Give the text that follows, and skip it. The operand is its length.
pub const TEXT: u8 = 0x13;

// From here on, the instructions take a value from the stack.

/// Store the value in a place.
pub const STORE: u8 = 0x14;
/// Jump forward if the value is 0. The operand is the distance.
pub const JUMP_ZERO: u8 = 0x15;
/// An element of an array. The value is its index, and the operand is twice the array's number. If one
/// is added to that, the element gets the next value from the stack. Otherwise it is given.
pub const ELEMENT: u8 = 0x16;
/// Call the device function with this number in the program's own table. It takes as many values as the
/// table says.
pub const DEVICE: u8 = 0x17;

// ---- Without such an operand ----

/// Jump if the value is not 0. Behind it: the distance, 1 byte from -128 to 127.
pub const JUMP_NOT_ZERO: u8 = 0x18;
/// The same with 2 bytes.
pub const JUMP_NOT_ZERO_LONG: u8 = 0x19;
/// Leave a `function` with this value.
pub const LEAVE_WITH_VALUE: u8 = 0x1a;
/// Jump if the value is 0. Behind it: the distance, 2 bytes.
pub const JUMP_ZERO_LONG: u8 = 0x1b;

pub const NOT: u8 = 0x1c;
pub const NEGATIVE: u8 = 0x1d;
pub const ABSOLUTE: u8 = 0x1e;
pub const SIGN: u8 = 0x1f;

// From here on, the instructions take two values. True is -1, false is 0.

pub const OR: u8 = 0x20;
pub const XOR: u8 = 0x21;
pub const AND: u8 = 0x22;
pub const ADD: u8 = 0x23;
pub const SUBTRACT: u8 = 0x24;
pub const MULTIPLY: u8 = 0x25;
pub const DIVIDE: u8 = 0x26;
pub const REMAINDER: u8 = 0x27;

/// The comparisons. The lower three bits say when one is true: 1 if the left value is less than the
/// right one, 2 if they are equal, 4 if it is greater.
pub const LESS: u8 = 0x28 + 1;
pub const EQUAL: u8 = 0x28 + 2;
pub const LESS_OR_EQUAL: u8 = 0x28 + 3;
pub const GREATER: u8 = 0x28 + 4;
pub const NOT_EQUAL: u8 = 0x28 + 5;
pub const GREATER_OR_EQUAL: u8 = 0x28 + 6;

// ---- The short form ----

/// From this byte on, the instruction and its operand share one byte.
pub const SHORT: u8 = 0x40;

/// The instruction and its operand from a byte of the short form.
pub fn from_short(byte: u8) -> (u8, u8) {
    ((byte >> 4) + 8, byte & 0x0f)
}

/// The byte of the short form, if there is one for this instruction and this operand.
pub fn to_short(instruction: u8, operand: u8) -> Option<u8> {
    match (instruction, operand) {
        (NEXT_NUMBER..=DEVICE, 0..=15) => Some((instruction - 8) << 4 | operand),
        _ => None,
    }
}

/// How many bytes follow an instruction and its operand. For a [`TEXT`] the letters come on top.
pub fn bytes_behind(instruction: u8) -> usize {
    match instruction {
        INCREASE | JUMP | JUMP_NOT_ZERO => 1,
        NEXT_PLACE | NEXT_NUMBER | JUMP_LONG | JUMP_ZERO_LONG | JUMP_NOT_ZERO_LONG => 2,
        NUMBER_SHORT | GOSUB | CALL | RESTORE => 2,
        NUMBER_LONG => 4,
        _ => 0,
    }
}

// ---- Places ----

/// How many variables a program can have, and how many slots a procedure.
///
/// A *place* is a number from 0 to 255 that names one of them. Every fourth place, beginning with 3, is
/// a slot of the procedure that is running: its arguments come first, and then its own variables. All
/// others are variables of the program. So the short form reaches 12 variables and 4 slots.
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

/// Marks a function in the first byte of a procedure.
pub const GIVES_VALUE: u8 = 0x80;

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever has a short form comes out of it as it was, and every byte from `SHORT` on is one.
    #[test]
    fn the_short_form_goes_both_ways() {
        let mut count = 0;
        for instruction in 0..SHORT {
            for operand in 0..=255 {
                if let Some(byte) = to_short(instruction, operand) {
                    assert!(byte >= SHORT);
                    assert_eq!(from_short(byte), (instruction, operand));
                    count += 1;
                }
            }
        }
        assert_eq!(count, 256 - usize::from(SHORT));
        // The two examples from the top of this file.
        assert_eq!((NUMBER, to_short(NUMBER, 5)), (0x11, Some(0x95)));
    }

    /// Every place belongs to one variable or to one slot.
    #[test]
    fn every_place_is_used_once() {
        let mut places: std::vec::Vec<usize> = (0..VARIABLES).map(place_of_variable).collect();
        places.extend((0..SLOTS).map(place_of_slot));
        places.sort_unstable();
        assert!(places.into_iter().eq(0..256));
    }
}
