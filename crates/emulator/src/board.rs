//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The PC in the role of a sensor board.
//!
//! No module needs code of its own here. A function that does something is printed with its arguments,
//! and a function that gives a value takes it from the readings on the command line. Only time and
//! `print` are special. A display can become so later, to show a picture.

use crate::flash::{Memory, CHIPS};
use mote_machine::function::{self, Function};
use mote_machine::interpreter::Device;
use mote_machine::program::Program;
use mote_modules::files::Files;
use mote_modules::print::{self, Output};
use mote_modules::programs::Programs;
use mote_translator::RadioName;
use std::collections::{BTreeSet, HashMap};
use std::io::Write;

/// How the output looks.
#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    /// With the time on the sensor's clock in front of every line, and a bar where the line is what
    /// the program printed.
    Timed,
    /// Only what the program does.
    Plain,
}

/// The answers of one device function, used in turn.
struct Readings {
    values: Vec<i32>,
    next: usize,
}

/// `'output` is how long the board may use the channel it writes to.
pub struct Board<'output> {
    output: &'output mut dyn Write,
    pub style: Style,
    /// Milliseconds since the start. Only sleeping and pausing take time here.
    pub clock: u64,
    pub sleeps: u32,
    /// The names that go over the radio, so that they can be shown like a receiver does. A translated file has none.
    pub radio_names: Vec<RadioName>,
    /// The files of this sensor. They are really written, into the PC's memory.
    pub programs: Programs<Files<Memory>>,
    /// The program has printed something and not ended the line.
    line_open: bool,
    readings: HashMap<String, Readings>,
    missing: BTreeSet<String>,
}

impl<'output> Board<'output> {
    pub fn new(output: &'output mut dyn Write) -> Board<'output> {
        Board {
            output,
            style: Style::Timed,
            clock: 0,
            sleeps: 0,
            radio_names: Vec::new(),
            programs: Programs::new(Files::new(Memory::new(CHIPS[0]), usize::MAX)),
            line_open: false,
            readings: HashMap::new(),
            missing: BTreeSet::new(),
        }
    }

    /// Take readings in the form `adc.read.2=521,530`, or `adc.read=521` for all channels. A pin has the name that
    /// stands on the board, as in `pin.read.C1=0`.
    pub fn add_reading(&mut self, text: &str) -> Result<(), String> {
        let wrong = format!("`{text}` is neither an option nor a reading such as adc.read.2=521,530");
        let (name, list) = match text.split_once('=') {
            Some(parts) => parts,
            None => return Err(wrong),
        };
        let key = match key_of_readings(name) {
            Some(key) => key,
            None => return Err(format!("`{name}` is no device function that gives a value")),
        };
        let mut values = Vec::new();
        for value in list.split(',') {
            match value.trim().parse() {
                Ok(value) => values.push(value),
                Err(_) => return Err(wrong),
            }
        }
        self.readings.insert(key, Readings { values, next: 0 });
        Ok(())
    }

    /// The sensor starts again after a power failure, with the flash as it is.
    pub fn power_returns(&mut self, cells: usize) {
        self.report("(the power failed and is back)");
        let flash = self.programs.store.flash().clone();
        self.programs = Programs::new(Files::new(flash.with_power(None), cells));
    }

    /// The functions that had no readings.
    pub fn missing_functions(&self) -> Vec<String> {
        self.missing.iter().cloned().collect()
    }

    /// Show something. If nobody reads it any more, as with `mote run x.bas | head`, the text is lost and
    /// the emulator goes on.
    fn show(&mut self, text: &str) {
        let _ = self.output.write_all(text.as_bytes());
    }

    /// Print what a device function does, on a line of its own.
    fn report(&mut self, text: &str) {
        if self.line_open {
            self.end_line();
        }
        if self.style == Style::Timed {
            self.show(&format!("{:>9}   ", time(self.clock)));
        }
        self.show(&format!("{text}\n"));
    }

    /// A call as it would stand in the program: `radio.send "moisture", 521`
    fn call_text(&self, description: &function::Description, arguments: &[i32], program: &Program) -> String {
        let mut text = match description.function {
            function::RUN => String::from("run"),
            _ => String::from(description.name),
        };
        for (index, argument) in arguments.iter().enumerate() {
            text.push_str(if index == 0 { " " } else { ", " });
            let word = match description.arguments.get(index) {
                Some(function::Argument::Text | function::Argument::File) => {
                    format!("\"{}\"", String::from_utf8_lossy(program.text(*argument)))
                }
                Some(function::Argument::Name) => self.name_text(*argument),
                // The plain form is for comparisons with FreeBASIC, which knows nothing about pins.
                _ if self.style == Style::Timed && index == 0 && is_pin(description.name, *argument) => {
                    format!("&h{argument:X}")
                }
                _ => argument.to_string(),
            };
            text.push_str(&word);
        }
        text
    }

    /// A name that goes over the radio, in quotes. Without the list there is only its number.
    fn name_text(&self, number: i32) -> String {
        for known in &self.radio_names {
            if i32::from(known.number) == number {
                return format!("\"{}\"", known.name);
            }
        }
        number.to_string()
    }

    /// The next reading of a function that gives a value.
    fn read(&mut self, name: &str, arguments: &[i32]) -> Option<i32> {
        let mut key = String::from(name);
        for argument in arguments {
            key.push_str(&format!(".{argument}"));
        }
        // The readings for these arguments, or else those for all.
        let found = if self.readings.contains_key(&key) { key.as_str() } else { name };
        match self.readings.get_mut(found) {
            Some(readings) => {
                let value = readings.values[readings.next];
                readings.next = (readings.next + 1) % readings.values.len();
                Some(value)
            }
            None => {
                // As it can be given on the command line.
                let shown = match arguments {
                    [pin] if is_pin(name, *pin) => format!("{name}.{pin:X}"),
                    _ => key,
                };
                self.missing.insert(shown);
                None
            }
        }
    }
}

/// Printed letters go to the PC's output, with the sensor's time at the beginning of a line.
impl Output for Board<'_> {
    fn write(&mut self, letters: &[u8]) {
        if !self.line_open && self.style == Style::Timed {
            self.show(&format!("{:>9} | ", time(self.clock)));
        }
        self.line_open = true;
        let _ = self.output.write_all(letters);
    }

    fn end_line(&mut self) {
        self.write(b"\n");
        self.line_open = false;
    }
}

impl Device for Board<'_> {
    fn call(&mut self, function: Function, arguments: &[i32], program: &Program) -> Option<i32> {
        // The module `print` is the same as in a firmware. Only its output is another one.
        if let Some(answer) = print::call(self, function, arguments, program) {
            return Some(answer);
        }
        // So is the module `file`. It says what it has done, and nothing if it could not do it.
        if let Some(answer) = self.programs.call(function, arguments, program) {
            let changes = !matches!(function, function::FILE_READ | function::FILE_SIZE);
            if let (true, 1, Some(description)) = (changes, answer, function::by_number(function)) {
                let text = self.call_text(description, arguments, program);
                self.report(&text);
            }
            return Some(answer);
        }
        match (function, arguments) {
            (function::TIME_PAUSE, [milliseconds]) => self.clock += u64::from(milliseconds.max(&0).unsigned_abs()),
            (function::TIME_SLEEP, [seconds]) => {
                self.report(&format!("sleep {seconds}"));
                self.clock += u64::from(seconds.max(&0).unsigned_abs()) * 1000;
                self.sleeps += 1;
            }
            // The translator uses these two wherever it can, whichever way the program is written. So all look alike here.
            (function::PIN_HIGH, [pin]) => return self.call(function::PIN_WRITE, &[*pin, 1], program),
            (function::PIN_LOW, [pin]) => return self.call(function::PIN_WRITE, &[*pin, 0], program),
            _ => {
                // A function without a name comes from a newer version. This hardware lacks it.
                let description = function::by_number(function)?;
                if description.gives_value {
                    return self.read(description.name, arguments);
                }
                let text = self.call_text(description, arguments, program);
                self.report(&text);
            }
        }
        Some(0)
    }
}

/// Whether the first argument of this function is a pin of a CH32. Its name on the board begins with a letter, and that
/// is a hexadecimal digit: PC4 is `&hC4`.
fn is_pin(function: &str, number: i32) -> bool {
    function.starts_with("pin.") && (0xa0..=0xff).contains(&number)
}

/// The readings for `pin.read.C1` have the key `pin.read.193`, like the call in the program. `None` if there is no such
/// function, or if this cannot be its arguments.
fn key_of_readings(name: &str) -> Option<String> {
    for description in function::FUNCTIONS {
        let is_number = |argument: &function::Argument| *argument == function::Argument::Number;
        let is_reading = description.gives_value && description.arguments.iter().all(is_number);
        match name.strip_prefix(description.name) {
            Some("") if is_reading => return Some(String::from(name)),
            Some(rest) if is_reading && rest.starts_with('.') => {
                let mut key = String::from(description.name);
                let arguments: Vec<&str> = rest[1..].split('.').collect();
                for argument in &arguments {
                    let number = match i32::from_str_radix(argument, 16) {
                        Ok(number) if is_pin(description.name, number) && argument.starts_with(char::is_alphabetic) => {
                            number
                        }
                        // `ok()?` leaves this function with `None` if it is no number at all.
                        _ => argument.parse().ok()?,
                    };
                    key.push_str(&format!(".{number}"));
                }
                return (arguments.len() == description.arguments.len()).then_some(key);
            }
            _ => {}
        }
    }
    None
}

/// Milliseconds as hours, minutes and seconds.
pub fn time(milliseconds: u64) -> String {
    let seconds = milliseconds / 1000;
    format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}
