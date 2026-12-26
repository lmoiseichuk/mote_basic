//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The CH32V003: 16 KB of flash and 2 KB of RAM. What the names mean is explained in ch32v002.rs.

mod ch32v00x;
pub use ch32v00x::*;

use ch32_metapac::RCC;

pub const NUMBERS: usize = 320;
pub const FLASH_LENGTH: usize = 0x4000;
pub const PAGE_SIZE: usize = 64;

#[cfg(feature = "print_memory")]
pub const LETTERS: usize = 128;

pub fn park_pins() {
    RCC.apb2pcenr().modify(|w| {
        w.set_iopaen(true);
        w.set_iopcen(true);
        w.set_iopden(true);
    });
    park_ports();
}

#[cfg(feature = "adc")]
pub mod adc {
    use crate::clock;
    pub use ch32_metapac::ADC1 as ADC;
    use ch32_metapac::RCC;

    pub fn start() {
        RCC.apb2pcenr().modify(|w| w.set_adc1en(true));
    }

    /// Channels 0 to 7 are the pins PA2, PA1, PC4, PD2, PD3, PD5, PD6 and PD4, and 8 is a fixed voltage of 1.2 V.
    pub fn has(channel: i32) -> bool {
        matches!(channel, 0..=8)
    }

    /// Whenever this converter has been switched on, it has to measure its own error.
    pub fn prepare() {
        ADC.ctlr2().modify(|w| w.set_rstcal(true));
        clock::wait_for(|| !ADC.ctlr2().read().rstcal());
        ADC.ctlr2().modify(|w| w.set_cal(true));
        clock::wait_for(|| !ADC.ctlr2().read().cal());
        // The error lies where a reading would, and looks like one that is finished. Fetching it ends that.
        ADC.rdatar().read();
    }

    /// This converter counts to 1023 only. The two bits that are missing are taken from the front, so that 0 stays 0
    /// and 1023 becomes 4095.
    pub fn twelve_bits(value: u16) -> u16 {
        value << 2 | value >> 8
    }
}

#[cfg(feature = "dac")]
pub mod dac {
    use ch32_metapac::gpio::Gpio;
    use ch32_metapac::timer::Adtm;
    use ch32_metapac::{GPIOC, RCC, TIM1};

    /// PC4, because no timer of this chip reaches PA2. PC4 is also channel 2 of the converter.
    pub const PIN: (Gpio, usize) = (GPIOC, 4);
    pub const TIMER: Adtm = TIM1;
    /// The fourth channel of the timer.
    pub const CHANNEL: usize = 3;

    pub fn start() {
        RCC.apb2pcenr().modify(|w| w.set_tim1en(true));
        // This timer is made for motors, and for their sake it has one more switch for all of its pins.
        TIMER.bdtr().write(|w| w.set_moe(true));
    }
}

#[cfg(feature = "print_serial")]
pub mod serial {
    use ch32_metapac::gpio::Gpio;
    use ch32_metapac::usart::Usart;
    use ch32_metapac::{AFIO, GPIOD, RCC, USART1};

    pub const LINE: Usart = USART1;
    /// Pin 1 of the CH32V003J4M6, for the same reason as on the CH32V002.
    pub const PIN: (Gpio, usize) = (GPIOD, 6);

    pub fn start() {
        RCC.apb2pcenr().modify(|w| {
            w.set_afioen(true);
            w.set_usart1en(true);
        });
        // The number for PD6 is 0b10, and its two bits lie apart.
        AFIO.pcfr1().modify(|w| w.set_usart1_rm1(true));
    }
}

#[cfg(feature = "time")]
pub mod deep_sleep {
    use ch32_metapac::RCC;

    pub const WAKE_UP_UNIT: usize = 0x4000_7008;
    pub const WAKE_UP_EVENT: usize = 9;
    pub const SLOW_CLOCK: (u32, u32) = (100_000, 150_000);
    pub const IS_STANDBY: bool = true;

    pub fn start() {
        RCC.apb1pcenr().modify(|w| w.set_pwren(true));
        RCC.rstsckr().modify(|w| w.set_lsion(true));
    }

    pub fn before() {}

    pub fn after() {}
}
