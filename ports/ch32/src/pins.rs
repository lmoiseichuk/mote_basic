//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The settings of the pins, for all modules.

use crate::chip;
use ch32_metapac::gpio::vals::{Cnf, Mode};
use ch32_metapac::gpio::Gpio;

/// Set one pin.
#[allow(dead_code)] // the core alone does not need it, and neither do some modules
pub fn set(port: Gpio, pin: usize, mode: Mode, configuration: Cnf) {
    let (register, place) = chip::settings(port, pin);
    register.modify(|w| {
        w.set_mode(place, mode);
        w.set_cnf(place, configuration);
    });
}

/// Whether a pin only listens, as it does until a module or the program makes it an output.
#[allow(dead_code)]
pub fn is_input(port: Gpio, pin: usize) -> bool {
    let (register, place) = chip::settings(port, pin);
    register.read().mode(place) == Mode::INPUT
}
