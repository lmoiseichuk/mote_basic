//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `pin`: `pin.write &hC4, 1` sets PC4 high, and `pin.read(&hC4)` gives 0 or 1.
//!
//! A pin that is read is connected to the supply through a weak resistor inside the chip for this moment. So a
//! button between the pin and ground needs no other part: it gives 0 while it is pressed. A pin that was
//! written stays an output, also in deep sleep, and can be read as well.

use crate::clock::{self, TICKS_PER_MICROSECOND};
use crate::pins;
use ch32_metapac::gpio::vals::{Cnf, Mode};
use ch32_metapac::gpio::Gpio;
use ch32_metapac::{GPIOA, GPIOC, GPIOD};
use mote_machine::function::{self, Function};
use mote_machine::interpreter::Device;
use mote_machine::program::Program;
use mote_modules::pin::port_and_pin;

pub struct Pin;

impl Pin {
    pub fn new() -> Pin {
        Pin
    }
}

impl Device for Pin {
    fn call(&mut self, function: Function, arguments: &[i32], _: &Program) -> Option<i32> {
        match (function, arguments) {
            (function::PIN_READ, [number]) => {
                let (port, pin) = find(*number)?;
                Some(read(port, pin))
            }
            (function::PIN_WRITE, [number, level]) => {
                let (port, pin) = find(*number)?;
                port.outdr().modify(|w| w.set_odr(pin, *level != 0));
                pins::set(port, pin, Mode::OUTPUT_10MHZ, Cnf::ANALOG_IN__PUSH_PULL_OUT);
                Some(0)
            }
            _ => None,
        }
    }
}

/// The pin with this number, if the chip has it.
fn find(number: i32) -> Option<(Gpio, usize)> {
    match port_and_pin(number)? {
        (0, pin @ 1..=2) => Some((GPIOA, pin)),
        (2, pin @ 0..=7) => Some((GPIOC, pin)),
        // PD1 is the probe's wire. A program could shut the probe out with it, so it is not given away.
        (3, 1) => None,
        (3, pin @ 0..=7) => Some((GPIOD, pin)),
        _ => None,
    }
}

fn read(port: Gpio, pin: usize) -> i32 {
    let is_input = port.cfglr().read().mode(pin) == Mode::INPUT;
    if is_input {
        // The output's value says where the resistor goes: up to the supply, or down to ground.
        port.outdr().modify(|w| w.set_odr(pin, true));
        pins::set(port, pin, Mode::INPUT, Cnf::PULL_IN__AF_PUSH_PULL_OUT);
        clock::wait_until(clock::now().wrapping_add(10 * TICKS_PER_MICROSECOND));
    }
    let level = port.indr().read().idr(pin);
    if is_input {
        pins::set(port, pin, Mode::INPUT, Cnf::ANALOG_IN__PUSH_PULL_OUT);
    }
    i32::from(level)
}
