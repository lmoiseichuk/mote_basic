//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The core of the firmware for the ESP32-C6: it finds the BASIC programs in the flash and runs them.
//!
//! It is complete without any module. Every program runs on it, and all device functions give the
//! program's own answers. What the hardware can do is added by the modules, see `board.rs`.

// There is no operating system: no standard library, and `main` is called by the start-up code.
#![no_std]
#![no_main]

mod board;
mod flash;
mod modules;
#[cfg(any(feature = "dac", feature = "pin"))]
mod pins;
mod program;

use esp_hal::clock::CpuClock;
use mote_machine::interpreter::{Device, Machine};
use mote_machine::program::Program;

// The boot loader looks at this before it starts a firmware.
esp_bootloader_esp_idf::esp_app_desc!();

/// The memory for the program's numbers: its variables, arrays and calculations. Four bytes each, so this is a
/// quarter of the chip's 512 KB.
const NUMBERS: usize = 32_768;
static mut CELLS: [i32; NUMBERS] = [0; NUMBERS];

/// How many instructions run before the core has a look around.
const STEPS: u32 = 1000;

#[esp_hal::main]
fn main() -> ! {
    // At its full speed of 160 MHz the chip is done earlier and can sleep again.
    esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    // The programs come first: they answer for the files, and the board for everything else.
    let area = flash::Area::new();
    let mut board = (program::all(area), board::new());
    // `&raw mut` gives only the address, and that is always allowed.
    let cells = &raw mut CELLS;
    // SAFETY: Rust cannot see who else changes a `static`. Here it is used once, and nowhere else.
    let cells = unsafe { &mut *cells };
    while let Some(program) = board.0.next_place().and_then(|place| program::at(area, place)) {
        run(program, &mut board, cells);
    }
    // There is no program, or the last one has ended. The processor stops until something happens.
    loop {
        // SAFETY: `wfi` means "wait for interrupt" and changes nothing.
        unsafe { core::arch::asm!("wfi") }
    }
}

/// Run a program until its end. If it needs more memory than there is, it is not started.
fn run(program: Program, board: &mut impl Device, cells: &mut [i32]) {
    // `let ... else` takes the value out of an `Ok`, and leaves if it was an `Err`.
    let Ok(mut machine) = Machine::new(program, cells) else { return };
    while machine.run(board, STEPS) {}
}

/// Rust calls this if something happens that must never happen. The chip starts again.
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    esp_hal::system::software_reset()
}
