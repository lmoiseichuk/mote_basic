//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `pin`: `pin.write 8, 1` or `pin.high 8` sets GPIO8 high, and `pin.read(9)` gives 0 or 1.
//!
//! A pin that is read is connected to the supply through a weak resistor inside the chip for this moment. So a
//! button between the pin and ground needs no other part: it gives 0 while it is pressed. A pin that was
//! written stays an output, also in light sleep, and can be read as well.

use crate::pins;
use esp_hal::gpio::OutputSignal;
use esp_hal::peripherals::GPIO;
use esp_hal::time::{Duration, Instant};
use mote_machine::function::{self, Function};
use mote_machine::interpreter::Device;
use mote_machine::program::Program;
use mote_modules::pin::written;

pub struct Pin;

impl Pin {
    pub fn new() -> Pin {
        Pin
    }
}

impl Device for Pin {
    fn call(&mut self, function: Function, arguments: &[i32], _: &Program) -> Option<i32> {
        match (function, arguments) {
            (function::PIN_READ, [number]) => Some(read(find(*number)?)),
            _ => {
                // `?` leaves with `None` if this is no function for setting a pin.
                let (number, high) = written(function, arguments)?;
                write(find(number)?, high);
                Some(0)
            }
        }
    }
}

/// The pin with this number, if a program can have it.
fn find(number: i32) -> Option<usize> {
    match number {
        // 12 and 13 are the USB cable, and from 24 on there is the flash.
        0..=11 | 14..=23 => Some(number as usize),
        _ => None,
    }
}

fn write(pin: usize, high: bool) {
    // One register sets pins high and another one sets them low. Each has one bit for every pin, and the pins
    // whose bit is 0 stay as they are.
    let bit = 1 << pin;
    match high {
        // SAFETY: every bit of these registers is a pin.
        true => GPIO::regs().out_w1ts().write(|w| unsafe { w.bits(bit) }),
        false => GPIO::regs().out_w1tc().write(|w| unsafe { w.bits(bit) }),
    };
    pins::send(pin, OutputSignal::GPIO);
}

fn read(pin: usize) -> i32 {
    let is_input = GPIO::regs().enable().read().bits() >> pin & 1 == 0;
    if is_input {
        pins::listen(pin, true, true);
        let start = Instant::now();
        while start.elapsed() < Duration::from_micros(10) {}
    }
    let level = GPIO::regs().in_().read().bits() >> pin & 1;
    if is_input {
        pins::listen(pin, false, false);
    }
    level as i32
}
