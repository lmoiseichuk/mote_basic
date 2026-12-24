//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `adc`: `adc.read(channel)` gives 0 for ground and 4095 for the supply voltage.
//!
//! The channels are those of the datasheet: 0 is PA2, 1 is PA1, 2 is PC4, 3 is PD2, 4 is PD3, 5 is PD5, 6 is
//! PD6 and 7 is PD4. Channel 8 is a fixed voltage of 1.2 V inside the chip, so
//! `1200 * 4096 \ adc.read(8)` is the supply voltage in millivolts.
//!
//! The converter takes about a milliamp, and it would go on doing so in deep sleep. So it is on only for the
//! moment of a reading.

use crate::clock::{self, TICKS_PER_MICROSECOND};
use ch32_metapac::adc::vals::{Extsel, SampleTime};
use ch32_metapac::{ADC, RCC};
use mote_machine::function::{self, Function};
use mote_machine::interpreter::Device;
use mote_machine::program::Program;

pub struct Adc;

impl Adc {
    pub fn new() -> Adc {
        RCC.pb2pcenr().modify(|w| w.set_adcen(true));
        // Look at a pin for 241 of the converter's ticks, 60 microseconds, so that also a divider of large
        // resistors is measured right.
        for channel in 0..=8 {
            ADC.samptr2().modify(|w| w.set_smp(channel, SampleTime::CYCLES241));
        }
        Adc
    }
}

impl Device for Adc {
    fn call(&mut self, function: Function, arguments: &[i32], _: &Program) -> Option<i32> {
        match (function, arguments) {
            (function::ADC_READ, [channel @ 0..=8]) => read(*channel as u8),
            // Any other channel does not exist, and the program gets its own answer.
            _ => None,
        }
    }
}

fn read(channel: u8) -> Option<i32> {
    // One conversion, and it begins when the program says so.
    ADC.rsqr3().write(|w| w.set_sq(0, channel));
    ADC.ctlr2().write(|w| {
        w.set_extsel(Extsel::SWSTART);
        w.set_exttrig(true);
        w.set_adon(true);
    });
    clock::wait_until(clock::now().wrapping_add(10 * TICKS_PER_MICROSECOND));
    ADC.ctlr2().modify(|w| w.set_swstart(true));
    let finished = clock::wait_for(|| ADC.statr().read().eoc());
    let value = ADC.rdatar().read().data();
    ADC.ctlr2().write(|w| w.set_adon(false));
    match finished {
        true => Some(i32::from(value)),
        false => None,
    }
}
