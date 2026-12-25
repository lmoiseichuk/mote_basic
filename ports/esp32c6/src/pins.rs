//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The settings of the pins, for all modules.
//!
//! These are the chip's own registers. The pins of esp-hal belong to somebody from the beginning to the end, but
//! here the BASIC program decides from one line to the next what a pin does.

use esp_hal::gpio::OutputSignal;
use esp_hal::peripherals::{GPIO, IO_MUX};

/// In the register of a pin, this means that it belongs to no fixed part of the chip.
const FREE: u8 = 1;

/// Let the pin follow a signal: `OutputSignal::GPIO` is the level that the module `pin` sets, and other parts of
/// the chip have signals of their own.
pub fn send(pin: usize, signal: OutputSignal) {
    // SAFETY: the first number says which signal it is, and the second one has a single bit for each pin.
    GPIO::regs().func_out_sel_cfg(pin).write(|w| unsafe { w.out_sel().bits(signal as u8) });
    listen(pin, true, false);
    GPIO::regs().enable_w1ts().write(|w| unsafe { w.bits(1 << pin) });
}

/// Whether the level of the pin can be read, and whether a weak resistor inside the chip connects it to the supply.
pub fn listen(pin: usize, on: bool, resistor: bool) {
    IO_MUX::regs().gpio(pin).modify(|_, w| {
        // SAFETY: the number has only the values that the manual lists.
        unsafe { w.mcu_sel().bits(FREE) };
        w.fun_ie().bit(on);
        w.fun_wpu().bit(resistor);
        w.fun_wpd().clear_bit()
    });
}
