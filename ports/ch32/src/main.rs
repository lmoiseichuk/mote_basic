//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The core of the firmware: it finds the BASIC program in the flash and runs it.
//!
//! It is complete without any module. Every program runs on it, and all device functions give the
//! program's own answers. What the hardware can do is added by the modules, see `board.rs`.

// There is no operating system: no standard library, and `main` is called by the start-up code.
#![no_std]
#![no_main]

mod board;
mod clock;
// Only for a processor without the instruction, which `m` stands for.
#[cfg(not(target_feature = "m"))]
mod division;
mod modules;
mod pins;
mod program;

use board::Board;
use mote_machine::interpreter::Machine;

/// The memory for the program's numbers: its variables, arrays and calculations. Four bytes each, out of the
/// 4 KB of RAM. A `static` has a fixed place, so the linker can check that it fits beside everything else.
static mut CELLS: [i32; 704] = [0; 704];

/// How many instructions run before the core has a look around.
const STEPS: u32 = 1000;

#[qingke_rt::entry]
fn main() -> ! {
    clock::set();
    pins::park();
    let mut board = Board::new();
    // `&raw mut` gives only the address, and that is always allowed.
    let cells = &raw mut CELLS;
    // SAFETY: Rust cannot see who else changes a `static`. Here it is used once, and nowhere else.
    let cells = unsafe { &mut *cells };
    run(&mut board, cells);
    // There is no program, or it has ended. The processor stops until something happens, and the probe
    // can still reach it.
    loop {
        clock::rest();
    }
}

/// Run the program until its end. A program that is damaged or needs more memory is not started.
fn run(board: &mut Board, cells: &mut [i32]) {
    // `let ... else` takes the value out of an `Ok`, and leaves if it was an `Err`.
    let Ok(program) = program::find() else { return };
    let Ok(mut machine) = Machine::new(program, cells) else { return };
    while machine.run(board, STEPS) {
        clock::set();
    }
}

/// Rust calls this if something happens that must never happen. The chip starts again.
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    clock::restart()
}
