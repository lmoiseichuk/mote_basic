//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The machine: everything a sensor needs to run a program, and nothing else.
//!
//! The same crate runs on a chip and in the emulator on the PC. What differs between them is only
//! the [`interpreter::Device`] they hand to the interpreter: real pins there, printed lines here.
//!
//! - [`instruction`] -- the numbers of the instructions
//! - [`function`] -- the numbers of the device functions, such as `adc.read`
//! - [`program`] -- the file format: how a program lies in flash
//! - [`interpreter`] -- runs it
//! - [`number`] -- a number as decimal text, for `print` and for displays

// `no_std` leaves out Rust's standard library, which expects an operating system. What remains is
// `core`: numbers, slices, `Option`, `Result`.
#![no_std]
// The compiler refuses the word `unsafe` in this crate. A wrong program can therefore give wrong
// numbers, but it can never write outside the memory it was given.
#![forbid(unsafe_code)]

pub mod function;
pub mod instruction;
pub mod interpreter;
pub mod number;
pub mod program;

// The tests run on the PC, so they may use the standard library (`Vec`, for example). `cfg(test)`
// means: only when compiling for `cargo test`.
#[cfg(test)]
extern crate std;
