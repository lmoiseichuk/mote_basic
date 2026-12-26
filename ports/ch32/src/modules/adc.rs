//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `adc`: `adc.read(channel)` gives 0 for ground and 4095 for the supply voltage.
//!
//! The channels are those of the chip's datasheet. One of them is a fixed voltage of 1.2 V inside the chip. On
//! the CH32V003, CH32V002 and CH32V006 it has the number 8, so `1200 * 4096 \ adc.read(8)` is the supply voltage in millivolts.
//!
//! The converter takes about a milliamp, and it would go on doing so in deep sleep. So it is on only for the
//! moment of a reading.

use crate::chip::adc::{self, ADC};
use crate::clock::{self, TICKS_PER_MICROSECOND};
use ch32_metapac::adc::regs::{Samptr1, Samptr2};
use ch32_metapac::adc::vals::Extsel;
use mote_machine::function::{self, Function};
use mote_machine::interpreter::Device;
use mote_machine::program::Program;

pub struct Adc;

impl Adc {
    pub fn new() -> Adc {
        adc::start();
        // Look at a pin for as long as the converter can, so that also a divider of large resistors is measured
        // right. Each channel has three bits for this time, and the longest is all three set: here for channels
        // 10 to 15, and below for 0 to 9.
        ADC.samptr1().write_value(Samptr1(0x0003_ffff));
        ADC.samptr2().write_value(Samptr2(0x3fff_ffff));
        Adc
    }
}

impl Device for Adc {
    fn call(&mut self, function: Function, arguments: &[i32], _: &Program) -> Option<i32> {
        match (function, arguments) {
            (function::ADC_READ, [channel]) if adc::has(*channel) => read(*channel as u8),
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
    adc::prepare();
    ADC.ctlr2().modify(|w| w.set_swstart(true));
    let finished = clock::wait_for(|| ADC.statr().read().eoc());
    let value = ADC.rdatar().read().data();
    ADC.ctlr2().write(|w| w.set_adon(false));
    match finished {
        true => Some(i32::from(adc::twelve_bits(value))),
        false => None,
    }
}
