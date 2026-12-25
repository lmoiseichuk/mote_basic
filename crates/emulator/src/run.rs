//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! Running a program. A sensor's program never ends by itself, so the emulator needs a limit.

use crate::board::Board;
use mote_machine::interpreter::Machine;
use mote_machine::program::Program;
use mote_modules::files::Flash;

pub struct Limits {
    /// Stop after so many `sleep`s.
    pub sleeps: u32,
    /// Stop when so many milliseconds have passed on the sensor's clock.
    pub clock: u64,
    /// Stop after so many instructions without a `sleep`.
    pub busy: u64,
    /// The memory for the program, in cells of 4 bytes.
    pub cells: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        // 4 KB is what a CH32V002 has.
        Limits { sleeps: 10, clock: u64::MAX, busy: 100_000_000, cells: 1024 }
    }
}

/// Why the run is over.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stop {
    Ended,
    Sleeps,
    Clock,
    Busy,
    /// While the flash was written.
    PowerFailed,
}

pub struct Outcome {
    pub stop: Stop,
    pub instructions: u64,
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
    let mut instructions = 0;
    let mut last_sleep = 0;
    let mut sleeps = 0;
    loop {
        let goes_on = machine.step(board);
        if board.programs.store.flash().has_failed() {
            return Ok(Outcome { stop: Stop::PowerFailed, instructions });
        }
        if !goes_on {
            return Ok(Outcome { stop: Stop::Ended, instructions });
        }
        instructions += 1;
        if board.sleeps > sleeps {
            sleeps = board.sleeps;
            last_sleep = instructions;
        }
        if sleeps >= limits.sleeps {
            return Ok(Outcome { stop: Stop::Sleeps, instructions });
        }
        if board.clock >= limits.clock {
            return Ok(Outcome { stop: Stop::Clock, instructions });
        }
        if instructions - last_sleep >= limits.busy {
            return Ok(Outcome { stop: Stop::Busy, instructions });
        }
    }
}

/// Run a whole sensor, as a firmware does it: boot, then the program that it asks for, and then boot again.
pub fn run_files(board: &mut Board, limits: &Limits) -> Result<Outcome, String> {
    let mut instructions = 0;
    let mut sleeps = board.sleeps;
    let mut since_sleep = 0;
    while let Some(start) = board.programs.next_place() {
        // Two programs can also start each other for ever.
        if since_sleep >= limits.busy {
            return Ok(Outcome { stop: Stop::Busy, instructions });
        }
        let flash = board.programs.store.flash();
        // A chip runs the program where it lies. Here a copy keeps the borrow checker out of the way: the program is
        // read while the files change. They never change where it lies, and the tests watch over that.
        let bytes = flash.bytes()[start..].to_vec();
        let program = match Program::open(&bytes) {
            Ok(program) => program,
            Err(_) => return Err(String::from("there is neither a good boot nor a good main")),
        };
        let outcome = run(&program, board, limits)?;
        let length = program.length();
        assert!(
            board.programs.store.flash().bytes()[start..start + length] == bytes[..length],
            "a program was changed while it ran"
        );
        instructions += outcome.instructions;
        since_sleep += outcome.instructions;
        if board.sleeps > sleeps {
            (sleeps, since_sleep) = (board.sleeps, 0);
        }
        if outcome.stop != Stop::Ended {
            return Ok(Outcome { stop: outcome.stop, instructions });
        }
    }
    Ok(Outcome { stop: Stop::Ended, instructions })
}
