//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The halves of the device modules that need no hardware.
//!
//! A firmware is the interpreter and some modules. Every module answers a few device functions, such as
//! `print` or `adc.read`. What it does with the hardware differs from chip to chip and stands in `ports`.
//! What is the same everywhere stands here, so that it exists once, and so that `cargo test` can check it
//! on the PC.
//!
//! - [`print`] -- what printed texts and numbers look like, for any output
//! - [`pin`] -- which pin `&hC4` is, and the ways to set one
//! - [`programs`] -- which program runs: boot, main, or the one that another program asks for
//! - [`files`] -- the files of a sensor: programs, updates of them, and numbers that are kept
//! - [`esp32`] -- where the files lie in the flash of an ESP32-C6, and how much of it they have
//! - [`sleep`] -- a long sleep, made of the short periods that a chip can count

#![no_std]
#![forbid(unsafe_code)]

pub mod esp32;
pub mod files;
pub mod pin;
pub mod print;
pub mod programs;
pub mod sleep;

#[cfg(test)]
extern crate std;
