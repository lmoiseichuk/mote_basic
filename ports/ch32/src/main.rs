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
// The chip that the build command names. Whichever it is, its name here is `chip`.
#[cfg(chip = "ch32v002")]
#[path = "chips/ch32v002.rs"]
mod chip;
#[cfg(chip = "ch32v003")]
#[path = "chips/ch32v003.rs"]
mod chip;
#[cfg(chip = "ch32x035")]
#[path = "chips/ch32x035.rs"]
mod chip;
#[cfg(not(any(chip = "ch32v002", chip = "ch32v003", chip = "ch32x035")))]
compile_error!("name the chip, for example: cargo build --release --config chips/ch32v002.toml");
mod clock;
// Only for a processor without the instruction, which `m` stands for.
#[cfg(not(target_feature = "m"))]
mod division;
mod modules;
mod pins;
mod program;

use mote_machine::interpreter::{Device, Machine};

/// The memory for the program's numbers. A `static` has a fixed place, so the linker can check that it fits
/// into the RAM beside everything else.
static mut CELLS: [i32; chip::NUMBERS] = [0; chip::NUMBERS];

/// How many steps the program runs before the core has a look around.
const STEPS: u32 = 1000;

#[qingke_rt::entry]
fn main() -> ! {
    clock::set();
    chip::park_pins();
    let mut board = board::new();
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
fn run(board: &mut impl Device, cells: &mut [i32]) {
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
