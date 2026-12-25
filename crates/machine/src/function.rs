//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The device functions: what a program can ask of the hardware.
//!
//! A function has two numbers, its module's and its own within the module, which goes from 0 to 15. A
//! larger module takes a second module number. A firmware contains only the modules its board has.
//! **A number is never used again for anything else**, not even after a function has gone, because
//! programs and sensors of very different age have to understand each other.
//!
//! In BASIC every device function is written `module.function`, for example `adc.read(2)`. A module may
//! have a family name in front of it, and the whole stays one name: `oled.ssd1306.flush`. Only `sleep`
//! and `print` have no dot, because they are words of the language itself.
//!
//! To add a function: a constant, and a line in [`FUNCTIONS`]. The translator finds it there; a
//! device that wants to offer it answers it in its `call`.

/// The two numbers of a device function.
///
/// The `derive` line asks the compiler to write the usual abilities itself: copying the value,
/// comparing it, showing it in a test's message. `PartialEq` and `Eq` also allow the constants below
/// to be used as patterns in a `match`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Function {
    pub module: u8,
    pub number: u8,
}

/// Time. `sleep` takes seconds and lets the chip sleep as deeply as it can; `time.pause` takes
/// milliseconds and only waits.
pub const TIME_SLEEP: Function = Function { module: 0, number: 0 };
pub const TIME_PAUSE: Function = Function { module: 0, number: 1 };

/// The word `print`, in its three parts: a text, a number, the end of the line. A number has a blank
/// or a minus sign in front of it and a blank behind it, as in QuickBASIC.
pub const PRINT_TEXT: Function = Function { module: 1, number: 0 };
pub const PRINT_NUMBER: Function = Function { module: 1, number: 1 };
pub const PRINT_LINE: Function = Function { module: 1, number: 2 };

/// Digital pins: 0 or 1. `pin.high 4` is a shorter `pin.write 4, 1`, and `pin.low 4` a shorter `pin.write 4, 0`.
pub const PIN_READ: Function = Function { module: 2, number: 0 };
pub const PIN_WRITE: Function = Function { module: 2, number: 1 };
pub const PIN_HIGH: Function = Function { module: 2, number: 2 };
pub const PIN_LOW: Function = Function { module: 2, number: 3 };

/// Analogue input.
pub const ADC_READ: Function = Function { module: 3, number: 0 };

/// Analogue output. A chip without a DAC can play it with a timer (PWM) and a filter.
pub const DAC_WRITE: Function = Function { module: 4, number: 0 };

/// The radio: a named value to whoever listens.
pub const RADIO_SEND: Function = Function { module: 5, number: 0 };

/// A small screen. Everything is drawn into memory, and `screen.show` makes it visible.
pub const SCREEN_CLEAR: Function = Function { module: 6, number: 0 };
pub const SCREEN_SHOW: Function = Function { module: 6, number: 1 };
pub const SCREEN_TEXT: Function = Function { module: 6, number: 2 };
pub const SCREEN_NUMBER: Function = Function { module: 6, number: 3 };
pub const SCREEN_BOX: Function = Function { module: 6, number: 4 };

/// A buzzer.
pub const TONE_PLAY: Function = Function { module: 7, number: 0 };

/// What an argument is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Argument {
    Number,
    /// A fixed text. The function receives its position; [`crate::program::Program::text`] gives the
    /// letters.
    Text,
}

/// Everything the translator has to know about a function.
#[derive(PartialEq, Eq, Debug)]
pub struct Description {
    pub name: &'static str,
    pub function: Function,
    pub arguments: &'static [Argument],
    pub gives_value: bool,
}

use Argument::{Number, Text};

/// All device functions.
///
/// Only the translator and the emulator look at this table. A firmware uses the constants, so the
/// linker leaves the names out of it.
pub static FUNCTIONS: &[Description] = &[
    Description { name: "sleep", function: TIME_SLEEP, arguments: &[Number], gives_value: false },
    Description { name: "time.pause", function: TIME_PAUSE, arguments: &[Number], gives_value: false },
    Description { name: "print text", function: PRINT_TEXT, arguments: &[Text], gives_value: false },
    Description { name: "print number", function: PRINT_NUMBER, arguments: &[Number], gives_value: false },
    Description { name: "print line", function: PRINT_LINE, arguments: &[], gives_value: false },
    Description { name: "pin.read", function: PIN_READ, arguments: &[Number], gives_value: true },
    Description { name: "pin.write", function: PIN_WRITE, arguments: &[Number, Number], gives_value: false },
    Description { name: "pin.high", function: PIN_HIGH, arguments: &[Number], gives_value: false },
    Description { name: "pin.low", function: PIN_LOW, arguments: &[Number], gives_value: false },
    Description { name: "adc.read", function: ADC_READ, arguments: &[Number], gives_value: true },
    Description { name: "dac.write", function: DAC_WRITE, arguments: &[Number, Number], gives_value: false },
    Description { name: "radio.send", function: RADIO_SEND, arguments: &[Text, Number], gives_value: false },
    Description { name: "screen.clear", function: SCREEN_CLEAR, arguments: &[], gives_value: false },
    Description { name: "screen.show", function: SCREEN_SHOW, arguments: &[], gives_value: false },
    Description { name: "screen.text", function: SCREEN_TEXT, arguments: &[Number, Number, Text], gives_value: false },
    Description { name: "screen.number", function: SCREEN_NUMBER, arguments: &[Number; 3], gives_value: false },
    Description { name: "screen.box", function: SCREEN_BOX, arguments: &[Number; 4], gives_value: false },
    Description { name: "tone.play", function: TONE_PLAY, arguments: &[Number, Number], gives_value: false },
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

/// Find a function by its numbers.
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

    /// Two functions with the same numbers would answer for each other.
    #[test]
    fn every_function_has_its_own_name_and_numbers() {
        for (index, first) in FUNCTIONS.iter().enumerate() {
            for second in &FUNCTIONS[index + 1..] {
                assert!(first.function != second.function, "{} and {}", first.name, second.name);
                assert!(first.name != second.name, "{} twice", first.name);
            }
            // In the program file a number has 4 bits, and so many arguments fit into 3.
            assert!(first.function.number < 16, "{}", first.name);
            assert!(first.arguments.len() < 8, "{}", first.name);
        }
    }
}
