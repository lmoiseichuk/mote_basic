//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `print` on a serial line: PD6 sends, with 115,200 baud, 8 data bits, no parity and 1 stop bit.
//!
//! PD6 is pin 1 of the CH32V002J4M6. The usual pin for this is PD5, and on that chip it shares its place
//! with the probe's wire.

use crate::clock::{self, TICKS_PER_SECOND};
use crate::pins;
use ch32_metapac::gpio::vals::{Cnf, Mode};
use ch32_metapac::usart::regs::{Brr, Datar};
use ch32_metapac::{AFIO, GPIOD, RCC, USART1};
use mote_machine::function::Function;
use mote_machine::interpreter::Device;
use mote_machine::program::Program;
use mote_modules::print::{self, Output};

const BAUD: u32 = 115_200;

pub struct Print;

impl Print {
    pub fn new() -> Print {
        RCC.pb2pcenr().modify(|w| {
            w.set_afioen(true);
            w.set_usart1en(true);
        });
        // This number puts the sender on PD6.
        AFIO.pcfr1().modify(|w| w.set_usart1_rm(1));
        USART1.brr().write_value(Brr(TICKS_PER_SECOND / BAUD));
        USART1.ctlr1().write(|w| {
            w.set_ue(true);
            w.set_te(true);
        });
        pins::set(GPIOD, 6, Mode::OUTPUT_10MHZ, Cnf::PULL_IN__AF_PUSH_PULL_OUT);
        Print
    }
}

impl Output for Print {
    fn write(&mut self, letters: &[u8]) {
        for letter in letters {
            clock::wait_for(|| USART1.statr().read().txe());
            USART1.datar().write_value(Datar(u32::from(*letter)));
        }
        // Until the last letter is out: deep sleep would cut it off.
        clock::wait_for(|| USART1.statr().read().tc());
    }
}

impl Device for Print {
    fn call(&mut self, function: Function, arguments: &[i32], program: &Program) -> Option<i32> {
        print::call(self, function, arguments, program)
    }
}
