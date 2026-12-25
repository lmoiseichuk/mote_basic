//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The emulator: a sensor made of software, on the PC.
//!
//! It runs the same program file with the same interpreter as a real sensor. Only the hardware is
//! different: [`board`] prints what the program does, takes readings from the command line, and lets
//! an hour of sleep pass in no time.

pub mod board;
pub mod change;
pub mod command;
pub mod files;
pub mod flash;
pub mod image;
pub mod listing;
pub mod load;
pub mod run;
