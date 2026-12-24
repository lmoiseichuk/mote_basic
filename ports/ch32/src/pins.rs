//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The pins, as every module finds them.

use ch32_metapac::gpio::regs::Cfglr;
use ch32_metapac::gpio::vals::{Cnf, Mode};
use ch32_metapac::gpio::Gpio;
use ch32_metapac::{GPIOA, GPIOC, GPIOD, RCC};

/// Make every pin an analogue input. In this state a pin takes no current, whatever is connected to it, while
/// an input that nothing holds high or low can take a lot. A module then sets the pins that it needs.
pub fn park() {
    RCC.pb2pcenr().modify(|w| {
        w.set_iopaen(true);
        w.set_iopcen(true);
        w.set_iopden(true);
    });
    // Four bits for each pin, and 0 means analogue input.
    GPIOA.cfglr().write_value(Cfglr(0));
    GPIOC.cfglr().write_value(Cfglr(0));
    // PD1 is the probe's wire and stays as it is.
    GPIOD.cfglr().modify(|w| *w = Cfglr(w.0 & 0x0000_00f0));
}

/// Set one pin.
#[allow(dead_code)]
pub fn set(port: Gpio, pin: usize, mode: Mode, configuration: Cnf) {
    port.cfglr().modify(|w| {
        w.set_mode(pin, mode);
        w.set_cnf(pin, configuration);
    });
}
