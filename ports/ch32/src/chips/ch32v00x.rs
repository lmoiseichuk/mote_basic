//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! What the CH32V002 and the CH32V003 have in common.

use ch32_metapac::common::{Reg, RW};
use ch32_metapac::gpio::regs::Cfglr;
use ch32_metapac::gpio::vals::Mode;
use ch32_metapac::gpio::Gpio;
use ch32_metapac::rcc::vals::{Hpre, Sw};
use ch32_metapac::{GPIOA, GPIOC, GPIOD, RCC};

/// Both have 16 KB of flash. What the firmware leaves of it belongs to the programs.
pub const FLASH_LENGTH: usize = 0x4000;

/// How a pin is set that sends. The speed says how fast its voltage changes, and this one is fast enough for
/// everything here.
#[allow(dead_code)] // the core alone does not need it, and neither do some modules
pub const OUTPUT: Mode = Mode::OUTPUT_10MHZ;

/// Let the processor run with 8 MHz, as after a reset.
pub fn set_clock() {
    // HSI is the chip's own clock of 24 MHz, and a third of it is used.
    RCC.cfgr0().write(|w| {
        w.set_sw(Sw::HSI);
        w.set_hpre(Hpre::DIV3);
    });
    while RCC.cfgr0().read().sws() != Sw::HSI {}
    RCC.ctlr().modify(|w| w.set_pllon(false));
}

/// Make every pin an analogue input. The ports are already on.
pub fn park_ports() {
    // Four bits for each pin, and 0 means analogue input.
    GPIOA.cfglr().write_value(Cfglr(0));
    GPIOC.cfglr().write_value(Cfglr(0));
    // PD1 is the probe's wire and stays as it is.
    GPIOD.cfglr().modify(|w| *w = Cfglr(w.0 & 0x0000_00f0));
}

/// The register with the settings of a pin, and the pin's place in it.
#[allow(dead_code)]
pub fn settings(port: Gpio, pin: usize) -> (Reg<Cfglr, RW>, usize) {
    (port.cfglr(), pin)
}

/// The pin that a program names, if there is one. Port 0 is port A.
#[cfg(feature = "pin")]
pub fn find_pin(port: usize, pin: usize) -> Option<(Gpio, usize)> {
    match (port, pin) {
        (0, 1..=2) => Some((GPIOA, pin)),
        (2, 0..=7) => Some((GPIOC, pin)),
        // PD1 is the probe's wire. A program could shut the probe out with it, so it is not given away.
        (3, 1) => None,
        (3, 0..=7) => Some((GPIOD, pin)),
        _ => None,
    }
}
