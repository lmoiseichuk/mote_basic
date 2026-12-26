//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The CH32V006: 62 KB of flash and 8 KB of RAM. What the names mean is explained in ch32v002.rs.
//!
//! It is a CH32V002 with more memory, and in the larger cases also with more pins. So most of what it has stands in the
//! files that it shares with the others. What stands here takes precedence over them.

mod ch32v002_v006;
mod ch32v00x;
#[allow(unused_imports)] // the core alone needs nothing of it
pub use ch32v002_v006::*;
pub use ch32v00x::*;

use ch32_metapac::gpio::regs::Cfglr;
use ch32_metapac::{GPIOB, RCC};

pub const NUMBERS: usize = 1728;
pub const FLASH_LENGTH: usize = 0xf800;
pub const PAGE_SIZE: usize = 256;

#[cfg(feature = "print_memory")]
pub const LETTERS: usize = 512;

/// This chip has a port more. A small case has not all of the pins, and it does no harm to set the others.
pub fn park_pins() {
    RCC.pb2pcenr().modify(|w| {
        w.set_iopaen(true);
        w.set_iopben(true);
        w.set_iopcen(true);
        w.set_iopden(true);
    });
    GPIOB.cfglr().write_value(Cfglr(0));
    park_ports();
}

/// Port A has more pins here, and port B is new. The others are as on the smaller chips.
#[cfg(feature = "pin")]
pub fn find_pin(port: usize, pin: usize) -> Option<(ch32_metapac::gpio::Gpio, usize)> {
    match (port, pin) {
        (0, 0..=7) => Some((ch32_metapac::GPIOA, pin)),
        (1, 0..=6) => Some((GPIOB, pin)),
        _ => ch32v00x::find_pin(port, pin),
    }
}
