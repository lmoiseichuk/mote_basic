//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `dac`: `dac.write 0, value` makes a voltage at PA2, from 0 for ground to 4095 for the supply.
//!
//! The chip has no real DAC. A timer switches the pin on and off about 2,000 times a second, and the value says for how
//! much of the time it is on. Behind a resistor of 10 kilohms and a capacitor of 1 microfarad this is a
//! voltage. In deep sleep the timer stands still, so the voltage holds only while the program is awake.
//!
//! PA2 is also channel 0 of the converter: after `dac.write 0, x`, `adc.read(0)` shows what came out.

use crate::pins;
use ch32_metapac::gpio::vals::{Cnf, Mode};
use ch32_metapac::timer::vals::Ocm;
use ch32_metapac::{AFIO, GPIOA, RCC, TIM2};
use mote_machine::function::{self, Function};
use mote_machine::interpreter::Device;
use mote_machine::program::Program;

const LARGEST: i32 = 4095;

pub struct Dac;

impl Dac {
    pub fn new() -> Dac {
        Dac
    }
}

impl Device for Dac {
    fn call(&mut self, function: Function, arguments: &[i32], _: &Program) -> Option<i32> {
        match (function, arguments) {
            (function::DAC_WRITE, [0, value]) => {
                write((*value).clamp(0, LARGEST) as u16);
                Some(0)
            }
            _ => None,
        }
    }
}

fn write(value: u16) {
    RCC.pb1pcenr().modify(|w| w.set_tim2en(true));
    RCC.pb2pcenr().modify(|w| w.set_afioen(true));
    // This number puts the timer's third channel on PA2.
    AFIO.pcfr1().modify(|w| w.set_tim2_rm(0b101));
    // The timer counts from 0 to 4094, 4095 steps, and the pin is on while the count is below the value.
    TIM2.atrlr().write_value(LARGEST as u16 - 1);
    TIM2.chcvr(2).write_value(value);
    TIM2.chctlr_output(1).write(|w| w.set_ocm(0, Ocm::PWMMODE1));
    TIM2.ccer().write(|w| w.set_cce(2, true));
    TIM2.ctlr1().write(|w| w.set_cen(true));
    pins::set(GPIOA, 2, Mode::OUTPUT_10MHZ, Cnf::PULL_IN__AF_PUSH_PULL_OUT);
}
