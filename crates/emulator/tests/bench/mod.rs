//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The board of the tests. It is a module of every test file that needs it, and no test itself.

use mote_emulator::board::{Board, Style};
use mote_machine::function::{self, Function};
use mote_machine::interpreter::Device;
use mote_machine::program::Program;
use std::collections::HashMap;
use std::io::Write;

/// The board that runs the programs of the repository. Its readings go up and down by themselves, and it ends the
/// program. `freebasic/mote_pc.bas` does the same.
pub struct Bench<'output> {
    pub board: Board<'output>,
    /// How many readings each channel and each pin has given: the function, and the number there.
    taken: HashMap<(Function, i32), i32>,
    calls: u32,
    lines: u32,
}

impl<'output> Bench<'output> {
    pub fn new(output: &'output mut dyn Write) -> Bench<'output> {
        let mut board = Board::new(output);
        board.style = Style::Plain;
        Bench { board, taken: HashMap::new(), calls: 0, lines: 0 }
    }

    pub fn is_over(&self) -> bool {
        self.calls >= 400_000 || self.lines >= 20_000
    }
}

/// A number from 0 to 4095. It looks like chance, but for the same two numbers it is always the same.
fn by_chance(number: i32, channel: i32) -> i32 {
    let x = (number * 7919 + channel * 3571 + 4321) % 46337;
    (x * x + x) % 46337 % 4096
}

impl Device for Bench<'_> {
    fn call(&mut self, function: Function, arguments: &[i32], program: &Program) -> Option<i32> {
        // The three functions of `print` do not count: FreeBASIC prints without asking anybody.
        if matches!(function, function::PRINT_TEXT | function::PRINT_NUMBER | function::PRINT_LINE) {
            return self.board.call(function, arguments, program);
        }
        // Neither does `run`, which belongs to the language there.
        if function == function::RUN {
            return self.board.call(function, arguments, program);
        }
        self.calls += 1;
        match (function, arguments) {
            (function::ADC_READ | function::PIN_READ, [channel]) => {
                let taken = self.taken.entry((function, *channel)).or_insert(0);
                let number = *taken;
                *taken += 1;
                if function == function::PIN_READ {
                    // Every pin stays as it is for 8 or for 64 readings.
                    let steps = if by_chance(number / 64, channel + 256) % 2 == 1 { 8 } else { 64 };
                    return Some(by_chance(number / steps, *channel) % 2);
                }
                // Every channel goes from one number to the next, the odd ones in 16 steps and the even ones in 256.
                let steps = if channel % 2 == 0 { 256 } else { 16 };
                let (first, second) = (by_chance(number / steps, *channel), by_chance(number / steps + 1, *channel));
                Some(first + (second - first) * (number % steps) / steps)
            }
            _ => {
                let answer = self.board.call(function, arguments, program);
                // What changes a file says so only when it could.
                let is_silent = match function {
                    function::TIME_PAUSE | function::FILE_READ | function::FILE_SIZE => true,
                    function::FILE_CREATE | function::FILE_DELETE | function::FILE_WRITE | function::FILE_UPDATE => {
                        answer == Some(0)
                    }
                    _ => false,
                };
                if !is_silent {
                    self.lines += 1;
                }
                answer
            }
        }
    }
}
