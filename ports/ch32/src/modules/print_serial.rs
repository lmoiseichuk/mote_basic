//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `print` on a serial line, with 115,200 baud, 8 data bits, no parity and 1 stop bit.

use crate::chip::serial::{self, LINE, PIN};
use crate::chip::OUTPUT;
use crate::clock::{self, TICKS_PER_SECOND};
use crate::pins;
use ch32_metapac::gpio::vals::Cnf;
use ch32_metapac::usart::regs::{Brr, Datar};
use mote_machine::function::Function;
use mote_machine::interpreter::Device;
use mote_machine::program::Program;
use mote_modules::print::{self, Output};

const BAUD: u32 = 115_200;

pub struct Print;

impl Print {
    pub fn new() -> Print {
        serial::start();
        LINE.brr().write_value(Brr(TICKS_PER_SECOND / BAUD));
        LINE.ctlr1().write(|w| {
            w.set_ue(true);
            w.set_te(true);
        });
        pins::set(PIN.0, PIN.1, OUTPUT, Cnf::PULL_IN__AF_PUSH_PULL_OUT);
        Print
    }
}

impl Output for Print {
    fn write(&mut self, letters: &[u8]) {
        for letter in letters {
            clock::wait_for(|| LINE.statr().read().txe());
            LINE.datar().write_value(Datar(u32::from(*letter)));
        }
        // Until the last letter is out: deep sleep would cut it off.
        clock::wait_for(|| LINE.statr().read().tc());
    }
}

impl Device for Print {
    fn call(&mut self, function: Function, arguments: &[i32], program: &Program) -> Option<i32> {
        print::call(self, function, arguments, program)
    }
}
