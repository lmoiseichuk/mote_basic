//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The board: the modules that this firmware was built with.
//!
//! A module is a [`Device`], just like the whole board: it answers the device functions that it knows and
//! gives `None` to all others. Two devices together are a device again, which asks the second one if the first
//! has no answer. If none of them has one, the program gets its own.

#[cfg(feature = "adc")]
use crate::modules::adc::Adc;
#[cfg(feature = "dac")]
use crate::modules::dac::Dac;
#[cfg(feature = "pin")]
use crate::modules::pin::Pin;
#[cfg(feature = "print")]
use crate::modules::print::Print;
#[cfg(feature = "time")]
use crate::modules::time::Time;
use mote_machine::interpreter::{Device, NoDevice};

/// Start all modules, and put them together one by one.
///
/// Every `let board` makes a new variable with the same name out of the old one. Its type also is a new one each
/// time, and `impl Device` spares us from writing the last of them: it stands for "some type that is a device".
///
/// The new module comes first in each pair and the rest of the board second. The other way round everything would work
/// as well, but the firmware would be larger.
pub fn new() -> impl Device {
    let board = NoDevice;
    #[cfg(feature = "adc")]
    let board = (Adc::new(), board);
    #[cfg(feature = "dac")]
    let board = (Dac::new(), board);
    #[cfg(feature = "pin")]
    let board = (Pin::new(), board);
    #[cfg(feature = "print")]
    let board = (Print::new(), board);
    #[cfg(feature = "time")]
    let board = (Time::new(), board);
    board
}
