//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `print`, without the place where the letters go.
//!
//! A firmware has one of several modules `print`: one for a serial line, one for the probe's cable, later
//! perhaps one for a display. For a program they are all the same. Each of them only has to be an
//! [`Output`], and [`call`] does the rest.

use mote_machine::function::{self, Function};
use mote_machine::number::{decimal, LONGEST};
use mote_machine::program::Program;

/// A place that printed letters go to.
pub trait Output {
    fn write(&mut self, letters: &[u8]);

    /// The end of a line. A function with a body in a trait is only a proposal: an output that needs
    /// something else brings its own.
    fn end_line(&mut self) {
        self.write(b"\r\n");
    }
}

/// Answer the device functions of `print`, and `None` to all others.
pub fn call(output: &mut impl Output, function: Function, arguments: &[i32], program: &Program) -> Option<i32> {
    match (function, arguments) {
        (function::PRINT_TEXT, [text]) => output.write(program.text(*text)),
        (function::PRINT_NUMBER, [value]) => {
            // As in QuickBASIC: a blank in the place of the sign, and one behind the number.
            if *value >= 0 {
                output.write(b" ");
            }
            output.write(decimal(*value, &mut [0; LONGEST]));
            output.write(b" ");
        }
        (function::PRINT_LINE, _) => output.end_line(),
        _ => return None,
    }
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mote_machine::program::{checksum, FIRST};
    use std::vec::Vec;

    /// An output for the tests: it only collects the letters.
    impl Output for Vec<u8> {
        fn write(&mut self, letters: &[u8]) {
            self.extend(letters);
        }
    }

    #[test]
    fn a_line_of_texts_and_numbers() {
        // The smallest program file, with the letters "ab" behind its fixed part.
        let mut bytes = Vec::from([FIRST, 13, 0, 0, 0, 0, 0, b'a', b'b']);
        bytes.extend(checksum(&bytes).to_le_bytes());
        let program = match Program::open(&bytes) {
            Ok(program) => program,
            Err(fault) => panic!("{fault:?}"),
        };
        let mut output = Vec::new();
        let mut answers = Vec::new();
        // A text is its position, and in the upper half its length.
        let text = 7 | 2 << 16;
        for (function, argument) in
            [(function::PRINT_TEXT, text), (function::PRINT_NUMBER, 0), (function::PRINT_NUMBER, i32::MIN)]
        {
            answers.push(call(&mut output, function, &[argument], &program));
        }
        answers.push(call(&mut output, function::PRINT_LINE, &[], &program));
        assert_eq!(answers, [Some(0); 4]);
        assert_eq!(output, b"ab 0 -2147483648 \r\n");
        // Whatever else a program calls is the business of another module.
        assert_eq!(call(&mut output, function::ADC_READ, &[2], &program), None);
        assert_eq!(call(&mut output, function::PRINT_TEXT, &[], &program), None);
        assert_eq!(output.len(), 19);
    }
}
