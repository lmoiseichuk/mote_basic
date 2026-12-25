//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The CH32X035: 62 KB of flash and 20 KB of RAM. What the names mean is explained in ch32v002.rs.
//!
//! Its deep sleep takes about half a milliamp with the wake-up unit, thirty times as much as that of the CH32V002.
//! So it is a chip for devices with a cable, or for the workbench.

use ch32_metapac::common::{Reg, RW};
use ch32_metapac::gpio::regs::{Cfghr, Cfglr, Cfgxr};
use ch32_metapac::gpio::vals::Mode;
use ch32_metapac::gpio::Gpio;
use ch32_metapac::rcc::vals::Hpre;
use ch32_metapac::{GPIOA, GPIOB, GPIOC, RCC};

pub const NUMBERS: usize = 4096;
pub const PROGRAM_LENGTH: usize = 0xd800;
#[cfg(feature = "files")]
pub const PAGE_SIZE: usize = 256;

#[cfg(feature = "print_memory")]
pub const LETTERS: usize = 512;

/// This chip has only one speed for its pins.
#[allow(dead_code)] // the core alone does not need it, and neither do some modules
pub const OUTPUT: Mode = Mode::OUTPUT_50MHZ;

/// 8 MHz: the chip's own clock has 48, and a sixth of it is used.
pub fn set_clock() {
    RCC.cfgr0().write(|w| w.set_hpre(Hpre::DIV6));
}

/// Three ports with up to 24 pins each. A small case has not all of them, and it does no harm to set the others.
pub fn park_pins() {
    RCC.apb2pcenr().modify(|w| {
        w.set_iopaen(true);
        w.set_iopben(true);
        w.set_iopcen(true);
    });
    for port in [GPIOA, GPIOB, GPIOC] {
        port.cfglr().write_value(Cfglr(0));
        port.cfghr().write_value(Cfghr(0));
        // PC18 and PC19 are the probe's wires and stay as they are.
        port.cfgxr().modify(|w| *w = Cfgxr(w.0 & 0x0000_ff00));
    }
}

/// Every port has three registers with the settings of 8 pins each.
#[allow(dead_code)]
pub fn settings(port: Gpio, pin: usize) -> (Reg<Cfglr, RW>, usize) {
    let register = match pin / 8 {
        0 => port.cfglr().as_ptr(),
        1 => port.cfghr().as_ptr().cast(),
        _ => port.cfgxr().as_ptr().cast(),
    };
    // SAFETY: these are registers of the chip, and all three are made alike.
    (unsafe { Reg::from_ptr(register) }, pin % 8)
}

#[cfg(feature = "pin")]
pub fn find_pin(port: usize, pin: usize) -> Option<(Gpio, usize)> {
    match (port, pin) {
        (0, 0..=23) => Some((GPIOA, pin)),
        (1, 0..=21) => Some((GPIOB, pin)),
        // PC18 and PC19 are missing here, because they are the probe's wires.
        (2, 0..=7 | 10..=11 | 14..=17) => Some((GPIOC, pin)),
        _ => None,
    }
}

#[cfg(feature = "adc")]
pub mod adc {
    pub use ch32_metapac::ADC1 as ADC;
    use ch32_metapac::RCC;

    pub fn start() {
        RCC.apb2pcenr().modify(|w| w.set_adc1en(true));
        // This converter looks at a pin for 11 of its ticks at most. So the ticks are made as long as possible,
        // with a sixteenth of the processor's clock: then these are 22 microseconds.
        ADC.ctlr3().modify(|w| w.set_clk_div(0b0111_1111));
    }

    /// Channels 0 to 7 are the pins PA0 to PA7, 8 and 9 are PB0 and PB1, 10 to 13 are PC0 to PC3, and 15 is a fixed
    /// voltage of 1.2 V.
    pub fn has(channel: i32) -> bool {
        matches!(channel, 0..=13 | 15)
    }

    pub fn prepare() {}

    pub fn twelve_bits(value: u16) -> u16 {
        value
    }
}

#[cfg(feature = "dac")]
pub mod dac {
    use ch32_metapac::gpio::Gpio;
    use ch32_metapac::timer::Adtm;
    use ch32_metapac::{GPIOA, RCC, TIM2};

    /// PA2 is also channel 2 of the converter.
    pub const PIN: (Gpio, usize) = (GPIOA, 2);
    pub const TIMER: Adtm = TIM2;
    /// The third channel of the timer, which is on PA2 from the beginning.
    pub const CHANNEL: usize = 2;

    pub fn start() {
        RCC.apb1pcenr().modify(|w| w.set_tim2en(true));
        // This timer is made for motors, and for their sake it has one more switch for all of its pins.
        TIMER.bdtr().write(|w| w.set_moe(true));
    }
}

#[cfg(feature = "print_serial")]
pub mod serial {
    use ch32_metapac::gpio::Gpio;
    use ch32_metapac::usart::Usart;
    use ch32_metapac::{GPIOB, RCC, USART4};

    pub const LINE: Usart = USART4;
    /// PB0, which even the smallest of these chips has.
    pub const PIN: (Gpio, usize) = (GPIOB, 0);

    pub fn start() {
        RCC.apb1pcenr().modify(|w| w.set_usart4en(true));
    }
}

#[cfg(feature = "time")]
pub mod deep_sleep {
    use ch32_metapac::RCC;

    pub const WAKE_UP_UNIT: usize = 0x4002_6400;
    pub const WAKE_UP_EVENT: usize = 27;
    /// The slow clock is made from the chip's own clock of 48 MHz: a 1024th of it.
    pub const SLOW_CLOCK: (u32, u32) = (46_875, 46_875);
    /// In standby this chip turns its own supply down, and then its clock becomes 3.4 percent slower. Stop takes the
    /// same current as long as the wake-up unit is on, and the clock stays right.
    pub const IS_STANDBY: bool = false;

    pub fn start() {
        RCC.apb1pcenr().modify(|w| w.set_pwren(true));
    }

    pub fn before() {}

    pub fn after() {}
}
