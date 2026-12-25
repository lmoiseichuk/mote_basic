//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The device functions: what a program can ask of the hardware.
//!
//! A function is a number from 0 to 255. A firmware contains only the modules its board has.
//! **A number is never used again for anything else**, not even after a function has gone, because
//! programs and sensors of very different age have to understand each other.
//!
//! # The number tells the shape
//!
//! An old sensor may get a program with a function that it has never heard of, and it has to pass over it
//! all the same: take the arguments from the stack, and give the program's stub if a value has to come back.
//! So the number itself tells how many arguments there are and whether the function gives a value:
//!
//! - **From 16 on** the upper half of the byte is the shape: 1 without arguments, 2 with one, up to 7 with six,
//!   and 8 more if the function gives a value. The lower half counts the functions with this shape.
//! - **0 to 15** are the functions that programs use most, because the bytecode has an instruction of a single
//!   byte for each of them. Their shapes stand in a list, [`FREQUENT`].
//!
//! # Names
//!
//! In BASIC every device function is written `module.function`, for example `adc.read(2)`. A module may
//! have a family name in front of it, and the whole stays one name: `oled.ssd1306.flush`. Only `sleep`
//! and `print` have no dot, because they are words of the language itself.
//!
//! To add a function: a constant, and a line in [`FUNCTIONS`]. The translator finds it there; a
//! device that wants to offer it answers it in its `call`.

/// The number of a device function. `type` gives a second name to a type, to say what it is for.
pub type Function = u8;

/// A small radio: a named value to whoever listens. It sends the name's number, not its letters.
pub const RADIO_SEND: Function = 0;

/// Digital pins: 0 or 1. `pin.high 4` is a shorter `pin.write 4, 1`, and `pin.low 4` a shorter `pin.write 4, 0`.
pub const PIN_HIGH: Function = 1;
pub const PIN_LOW: Function = 2;
pub const PIN_READ: Function = 6;
pub const PIN_WRITE: Function = 10;

/// The word `print`, in its three parts: a text, a number, the end of the line. A number has a blank
/// or a minus sign in front of it and a blank behind it, as in QuickBASIC.
pub const PRINT_NUMBER: Function = 3;
pub const PRINT_TEXT: Function = 8;
pub const PRINT_LINE: Function = 9;

/// Analogue input.
pub const ADC_READ: Function = 4;

/// Time. `sleep` takes seconds and lets the chip sleep as deeply as it can; `time.pause` takes
/// milliseconds and only waits.
pub const TIME_PAUSE: Function = 5;
pub const TIME_SLEEP: Function = 7;

/// A small screen. Everything is drawn into memory, and `screen.show` makes it visible.
pub const SCREEN_NUMBER: Function = 11;
pub const SCREEN_TEXT: Function = 12;
pub const SCREEN_BOX: Function = 15;
pub const SCREEN_CLEAR: Function = takes(0);
pub const SCREEN_SHOW: Function = takes(0) + 1;

/// A buzzer.
pub const TONE_PLAY: Function = 13;

/// Analogue output. A chip without a DAC can play it with a timer (PWM) and a filter.
pub const DAC_WRITE: Function = 14;

/// So many letters fit into the name of a file.
pub const FILE_NAME: usize = 8;

/// Files. `run` ends this program and starts another one; if it is not there, the program gets 0 and goes on.
/// `file.size`, `file.read` and `file.write` are for files that hold numbers, and `file.update` puts a program that has
/// arrived in the place of an old one.
pub const RUN: Function = takes(1) | GIVES;
pub const FILE_DELETE: Function = takes(1);
pub const FILE_CREATE: Function = takes(2);
pub const FILE_WRITE: Function = takes(3);
pub const FILE_READ: Function = takes(2) | GIVES;
pub const FILE_UPDATE: Function = (takes(2) | GIVES) + 1;
pub const FILE_SIZE: Function = (takes(1) | GIVES) + 1;

/// The upper half of a function's number, if it takes so many arguments and gives no value. `const fn` means
/// that the compiler can work it out, so nothing of it is left in a firmware.
const fn takes(arguments: u8) -> u8 {
    (arguments + 1) << 4
}

/// This on top if it gives a value.
const GIVES: u8 = 0x80;

/// The shapes of the functions 0 to 15, written like the upper half of the other numbers.
const FREQUENT: [u8; 16] = [
    takes(2),         // radio.send
    takes(1),         // pin.high
    takes(1),         // pin.low
    takes(1),         // print number
    takes(1) | GIVES, // adc.read
    takes(1),         // time.pause
    takes(1) | GIVES, // pin.read
    takes(1),         // sleep
    takes(1),         // print text
    takes(0),         // print line
    takes(2),         // pin.write
    takes(3),         // screen.number
    takes(3),         // screen.text
    takes(2),         // tone.play
    takes(2),         // dac.write
    takes(4),         // screen.box
];

/// What a function takes from the stack, and whether it puts something there.
pub struct Shape {
    pub arguments: usize,
    pub gives_value: bool,
}

/// The shape of any function, known or not.
pub fn shape(function: Function) -> Shape {
    let shape = match FREQUENT.get(usize::from(function)) {
        Some(shape) => *shape,
        None => function,
    };
    // No function has the shapes 0 and 8. `wrapping_sub` goes round to the largest number there is, so such a
    // function would take whatever is on the stack.
    Shape { arguments: usize::from(shape >> 4 & 7).wrapping_sub(1), gives_value: shape & GIVES != 0 }
}

/// What an argument is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Argument {
    Number,
    /// A fixed text. The function receives its position; [`crate::program::Program::text`] gives the
    /// letters.
    Text,
    /// The name of a file: a text with 1 to [`FILE_NAME`] letters.
    File,
    /// In BASIC a fixed text, too, but the function receives a number from 0 to 255: the one that the name has in the
    /// list of the names that go over the radio.
    Name,
}

/// Everything the translator has to know about a function.
#[derive(PartialEq, Eq, Debug)]
pub struct Description {
    pub name: &'static str,
    pub function: Function,
    pub arguments: &'static [Argument],
    pub gives_value: bool,
}

use Argument::{File, Name, Number, Text};

/// All device functions, in the order of their numbers.
///
/// Only the translator and the emulator look at this table. A firmware uses the constants, so the
/// linker leaves the names out of it.
pub static FUNCTIONS: &[Description] = &[
    Description { name: "radio.send", function: RADIO_SEND, arguments: &[Name, Number], gives_value: false },
    Description { name: "pin.high", function: PIN_HIGH, arguments: &[Number], gives_value: false },
    Description { name: "pin.low", function: PIN_LOW, arguments: &[Number], gives_value: false },
    Description { name: "print number", function: PRINT_NUMBER, arguments: &[Number], gives_value: false },
    Description { name: "adc.read", function: ADC_READ, arguments: &[Number], gives_value: true },
    Description { name: "time.pause", function: TIME_PAUSE, arguments: &[Number], gives_value: false },
    Description { name: "pin.read", function: PIN_READ, arguments: &[Number], gives_value: true },
    Description { name: "sleep", function: TIME_SLEEP, arguments: &[Number], gives_value: false },
    Description { name: "print text", function: PRINT_TEXT, arguments: &[Text], gives_value: false },
    Description { name: "print line", function: PRINT_LINE, arguments: &[], gives_value: false },
    Description { name: "pin.write", function: PIN_WRITE, arguments: &[Number, Number], gives_value: false },
    Description { name: "screen.number", function: SCREEN_NUMBER, arguments: &[Number; 3], gives_value: false },
    Description { name: "screen.text", function: SCREEN_TEXT, arguments: &[Number, Number, Text], gives_value: false },
    Description { name: "tone.play", function: TONE_PLAY, arguments: &[Number, Number], gives_value: false },
    Description { name: "dac.write", function: DAC_WRITE, arguments: &[Number, Number], gives_value: false },
    Description { name: "screen.box", function: SCREEN_BOX, arguments: &[Number; 4], gives_value: false },
    Description { name: "screen.clear", function: SCREEN_CLEAR, arguments: &[], gives_value: false },
    Description { name: "screen.show", function: SCREEN_SHOW, arguments: &[], gives_value: false },
    Description { name: "file.delete", function: FILE_DELETE, arguments: &[File], gives_value: false },
    Description { name: "file.create", function: FILE_CREATE, arguments: &[File, Number], gives_value: false },
    Description { name: "file.write", function: FILE_WRITE, arguments: &[File, Number, Number], gives_value: false },
    Description { name: "run program", function: RUN, arguments: &[File], gives_value: true },
    Description { name: "file.size", function: FILE_SIZE, arguments: &[File], gives_value: true },
    Description { name: "file.read", function: FILE_READ, arguments: &[File, Number], gives_value: true },
    Description { name: "file.update", function: FILE_UPDATE, arguments: &[File, File], gives_value: true },
];

/// Find a function by the name it has in BASIC.
pub fn by_name(name: &str) -> Option<&'static Description> {
    for description in FUNCTIONS {
        if description.name == name {
            return Some(description);
        }
    }
    None
}

/// Find a function by its number.
pub fn by_number(function: Function) -> Option<&'static Description> {
    for description in FUNCTIONS {
        if description.function == function {
            return Some(description);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two functions with the same number would answer for each other.
    #[test]
    fn every_function_has_its_own_name_and_number() {
        for (index, first) in FUNCTIONS.iter().enumerate() {
            for second in &FUNCTIONS[index + 1..] {
                assert!(first.function != second.function, "{} and {}", first.name, second.name);
                assert!(first.name != second.name, "{} twice", first.name);
            }
            // What the number says about the function is true.
            let shape = shape(first.function);
            assert_eq!(
                (shape.arguments, shape.gives_value),
                (first.arguments.len(), first.gives_value),
                "{}",
                first.name
            );
        }
    }

    /// Also a function that nobody knows yet has its shape.
    #[test]
    fn every_number_has_a_shape() {
        for (number, arguments, gives_value) in
            [(0x1f, 0, false), (0x25, 1, false), (0x7f, 6, false), (0x90, 0, true), (0xfa, 6, true)]
        {
            assert_eq!((shape(number).arguments, shape(number).gives_value), (arguments, gives_value), "{number:02x}");
        }
        // A shape that no function has.
        assert_eq!((shape(0x8f).arguments, shape(0x8f).gives_value), (usize::MAX, true));
    }
}
