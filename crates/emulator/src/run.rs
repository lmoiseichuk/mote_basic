//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! Running a program. A sensor's program never ends by itself, so the emulator needs a limit.

use crate::board::Board;
use mote_machine::interpreter::Machine;
use mote_machine::program::Program;

pub struct Limits {
    /// Stop after so many `sleep`s.
    pub sleeps: u32,
    /// Stop after so many steps without a `sleep`.
    pub busy: u64,
    /// The memory for the program, in cells of 4 bytes.
    pub cells: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        // 4 KB is what a CH32V002 has.
        Limits { sleeps: 10, busy: 100_000_000, cells: 1024 }
    }
}

/// Why the run is over.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stop {
    Ended,
    Sleeps,
    Busy,
}

pub struct Outcome {
    pub stop: Stop,
    /// How many bytes of the program were run: one instruction each, or two of them.
    pub steps: u64,
}

pub fn run(program: &Program, board: &mut Board, limits: &Limits) -> Result<Outcome, String> {
    let mut cells = vec![0; limits.cells];
    let mut machine = match Machine::new(*program, &mut cells) {
        Ok(machine) => machine,
        Err(too_large) => {
            let (needed, given) = (too_large.0 * 4, limits.cells * 4);
            return Err(format!("the program needs {needed} bytes of memory, and there are {given}"));
        }
    };
    let mut steps = 0;
    let mut last_sleep = 0;
    let mut sleeps = 0;
    loop {
        if !machine.step(board) {
            return Ok(Outcome { stop: Stop::Ended, steps });
        }
        steps += 1;
        if board.sleeps > sleeps {
            sleeps = board.sleeps;
            last_sleep = steps;
        }
        if sleeps >= limits.sleeps {
            return Ok(Outcome { stop: Stop::Sleeps, steps });
        }
        if steps - last_sleep >= limits.busy {
            return Ok(Outcome { stop: Stop::Busy, steps });
        }
    }
}
