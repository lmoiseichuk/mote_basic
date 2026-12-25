//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The CH32V002: 16 KB of flash and 4 KB of RAM.
//!
//! Every chip has a file like this one, with the same names in it. It says what the chip has, and where. All
//! other files use these names and do not know which chip it is.

mod ch32v00x;
pub use ch32v00x::*;

use ch32_metapac::RCC;

/// The memory for the program's numbers: its variables, arrays and calculations. Four bytes each.
pub const NUMBERS: usize = 704;

/// How many bytes of the flash are erased and written at once.
#[cfg(feature = "files")]
pub const PAGE_SIZE: usize = 256;

/// How many of the last letters the module print_memory keeps.
#[cfg(feature = "print_memory")]
pub const LETTERS: usize = 512;

/// Make every pin an analogue input. In this state a pin takes no current, whatever is connected to it, while
/// an input that nothing holds high or low can take a lot. A module then sets the pins that it needs.
pub fn park_pins() {
    RCC.pb2pcenr().modify(|w| {
        w.set_iopaen(true);
        w.set_iopcen(true);
        w.set_iopden(true);
    });
    park_ports();
}

/// The converter from voltages to numbers.
#[cfg(feature = "adc")]
pub mod adc {
    pub use ch32_metapac::ADC;
    use ch32_metapac::RCC;

    pub fn start() {
        RCC.pb2pcenr().modify(|w| w.set_adcen(true));
    }

    /// Channels 0 to 7 are the pins PA2, PA1, PC4, PD2, PD3, PD5, PD6 and PD4, and 8 is a fixed voltage of 1.2 V.
    pub fn has(channel: i32) -> bool {
        matches!(channel, 0..=8)
    }

    /// What the converter needs whenever it has been switched on: this one nothing.
    pub fn prepare() {}

    /// A reading as a number from 0 to 4095: this converter gives it like that.
    pub fn twelve_bits(value: u16) -> u16 {
        value
    }
}

/// The timer that makes a voltage, and its pin.
#[cfg(feature = "dac")]
pub mod dac {
    use ch32_metapac::gpio::Gpio;
    use ch32_metapac::timer::Gptm;
    use ch32_metapac::{AFIO, GPIOA, RCC, TIM2};

    /// PA2 is also channel 0 of the converter: after `dac.write 0, x`, `adc.read(0)` shows what came out.
    pub const PIN: (Gpio, usize) = (GPIOA, 2);
    pub const TIMER: Gptm = TIM2;
    /// The timer has four channels, and this is the third.
    pub const CHANNEL: usize = 2;

    pub fn start() {
        RCC.pb1pcenr().modify(|w| w.set_tim2en(true));
        RCC.pb2pcenr().modify(|w| w.set_afioen(true));
        // This number puts the timer's third channel on PA2.
        AFIO.pcfr1().modify(|w| w.set_tim2_rm(0b101));
    }
}

/// The serial line, and the pin that sends.
#[cfg(feature = "print_serial")]
pub mod serial {
    use ch32_metapac::gpio::Gpio;
    use ch32_metapac::usart::Usart;
    use ch32_metapac::{AFIO, GPIOD, RCC, USART1};

    pub const LINE: Usart = USART1;
    /// Pin 1 of the CH32V002J4M6. The usual pin for this is PD5, and on that chip it shares its place with the
    /// probe's wire.
    pub const PIN: (Gpio, usize) = (GPIOD, 6);

    pub fn start() {
        RCC.pb2pcenr().modify(|w| {
            w.set_afioen(true);
            w.set_usart1en(true);
        });
        // This number puts the sender on PD6.
        AFIO.pcfr1().modify(|w| w.set_usart1_rm(1));
    }
}

/// Deep sleep, and the clock that runs in it.
#[cfg(feature = "time")]
pub mod deep_sleep {
    use ch32_metapac::{PWR, RCC};

    /// Where the wake-up unit's registers begin, and the event line on which it reports to the processor.
    pub const WAKE_UP_UNIT: usize = 0x4000_7008;
    pub const WAKE_UP_EVENT: usize = 9;

    /// The slow clock has at least and at most so many ticks a second, says the datasheet.
    pub const SLOW_CLOCK: (u32, u32) = (90_000, 172_000);

    /// There are two kinds of deep sleep. Standby is the deeper one, and stop is the other.
    pub const IS_STANDBY: bool = true;

    /// Two settings of the voltage regulator for the processor core: 1.2 V, as after a reset, and 1.0 V. The
    /// manual advises against running a program at 1.0 V only in a third one, 0b11.
    const NORMAL_VOLTAGE: u8 = 0b10;
    const LOW_VOLTAGE: u8 = 0b01;

    pub fn start() {
        RCC.pb1pcenr().modify(|w| w.set_pwren(true));
        RCC.rstsckr().modify(|w| w.set_lsion(true));
    }

    /// **The slow clock depends on the voltage of the processor core.** While the chip is awake that is 1.2 V, and
    /// in deep sleep 1.0 V, where the slow clock runs a tenth faster. So `sleep` lowers the voltage before it
    /// measures.
    pub fn before() {
        PWR.ctlr().modify(|w| w.set_ldo_mode(LOW_VOLTAGE));
    }

    pub fn after() {
        PWR.ctlr().modify(|w| w.set_ldo_mode(NORMAL_VOLTAGE));
    }
}
