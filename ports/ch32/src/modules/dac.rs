//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `dac`: `dac.write 0, value` makes a voltage at a pin, from 0 for ground to 4095 for the supply.
//!
//! These chips have no real DAC. A timer switches the pin on and off about 2,000 times a second, and the value says for
//! how much of the time it is on. Behind a resistor of 10 kilohms and a capacitor of 1 microfarad this is a
//! voltage. In deep sleep the timer stands still, so the voltage holds only while the program is awake.

use crate::chip::dac::{self, CHANNEL, PIN, TIMER};
use crate::chip::OUTPUT;
use crate::pins;
use ch32_metapac::gpio::vals::Cnf;
use ch32_metapac::timer::vals::Ocm;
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
    dac::start();
    // The timer counts from 0 to 4094, 4095 steps, and the pin is on while the count is below the value.
    TIMER.atrlr().write_value(LARGEST as u16 - 1);
    TIMER.chcvr(CHANNEL).write_value(value);
    // Two channels share a register.
    TIMER.chctlr_output(CHANNEL / 2).write(|w| w.set_ocm(CHANNEL % 2, Ocm::PWMMODE1));
    TIMER.ccer().write(|w| w.set_cce(CHANNEL, true));
    TIMER.ctlr1().write(|w| w.set_cen(true));
    pins::set(PIN.0, PIN.1, OUTPUT, Cnf::PULL_IN__AF_PUSH_PULL_OUT);
}
