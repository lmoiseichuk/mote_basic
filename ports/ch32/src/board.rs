//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The board: the modules that this firmware was built with.
//!
//! A module is a [`Device`], just like the whole board: it answers the device functions that it knows and
//! gives `None` to all others. The board passes a call from one module to the next until one of them
//! answers. If none does, the program gets its own answer.
//!
//! A new module needs three things here: its place in the board, its start, and its turn in `call`.

#[cfg(feature = "adc")]
use crate::modules::adc::Adc;
#[cfg(feature = "dac")]
use crate::modules::dac::Dac;
#[cfg(feature = "pin")]
use crate::modules::pin::Pin;
#[cfg(feature = "print")]
use crate::modules::print::Print;
#[cfg(feature = "time")]
use crate::modules::time::Time;
use mote_machine::function::Function;
use mote_machine::interpreter::Device;
use mote_machine::program::Program;

pub struct Board {
    #[cfg(feature = "adc")]
    adc: Adc,
    #[cfg(feature = "dac")]
    dac: Dac,
    #[cfg(feature = "pin")]
    pin: Pin,
    #[cfg(feature = "print")]
    print: Print,
    #[cfg(feature = "time")]
    time: Time,
}

impl Board {
    /// Start all modules.
    pub fn new() -> Board {
        Board {
            #[cfg(feature = "adc")]
            adc: Adc::new(),
            #[cfg(feature = "dac")]
            dac: Dac::new(),
            #[cfg(feature = "pin")]
            pin: Pin::new(),
            #[cfg(feature = "print")]
            print: Print::new(),
            #[cfg(feature = "time")]
            time: Time::new(),
        }
    }
}

impl Device for Board {
    // Without any module nobody looks at the arguments.
    #[allow(unused_variables)]
    fn call(&mut self, function: Function, arguments: &[i32], program: &Program) -> Option<i32> {
        #[cfg(feature = "adc")]
        if let Some(answer) = self.adc.call(function, arguments, program) {
            return Some(answer);
        }
        #[cfg(feature = "dac")]
        if let Some(answer) = self.dac.call(function, arguments, program) {
            return Some(answer);
        }
        #[cfg(feature = "pin")]
        if let Some(answer) = self.pin.call(function, arguments, program) {
            return Some(answer);
        }
        #[cfg(feature = "print")]
        if let Some(answer) = self.print.call(function, arguments, program) {
            return Some(answer);
        }
        #[cfg(feature = "time")]
        if let Some(answer) = self.time.call(function, arguments, program) {
            return Some(answer);
        }
        None
    }
}
