//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The command `mote`.

use mote_emulator::command;
use std::process::ExitCode;

fn main() -> ExitCode {
    // The first argument is the name of the command itself.
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match command::execute(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(text) => {
            eprintln!("{text}");
            ExitCode::FAILURE
        }
    }
}
