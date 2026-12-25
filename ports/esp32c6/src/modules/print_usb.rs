//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `print` over the chip's own USB cable. On the computer it is a serial port, whatever speed is set
//! there.

use esp_hal::peripherals::USB_DEVICE;
use esp_hal::time::{Duration, Instant};
use esp_hal::usb::usb_serial_jtag::UsbSerialJtag;
use esp_hal::Blocking;
use mote_machine::function::Function;
use mote_machine::interpreter::Device;
use mote_machine::program::Program;
use mote_modules::print::{self, Output};

/// How long a letter waits for the computer to take the ones before it.
const PATIENCE: Duration = Duration::from_millis(50);

pub struct Print {
    line: UsbSerialJtag<'static, Blocking>,
    /// Whether the last letter was taken. If nobody listens, only the first letter waits.
    is_heard: bool,
}

impl Print {
    pub fn new() -> Print {
        // SAFETY: only this module uses the line.
        Print { line: UsbSerialJtag::new(unsafe { USB_DEVICE::steal() }), is_heard: true }
    }

    fn write_letter(&mut self, letter: u8) {
        let start = Instant::now();
        while self.line.write_byte_nb(letter).is_err() {
            if !self.is_heard || start.elapsed() > PATIENCE {
                // The letter is lost, and the program goes on.
                self.is_heard = false;
                return;
            }
        }
        self.is_heard = true;
    }
}

impl Output for Print {
    fn write(&mut self, letters: &[u8]) {
        for letter in letters {
            self.write_letter(*letter);
        }
        // The chip collects 64 letters before it sends them. This sends those that it has. Whether they arrive is
        // seen with the next letter.
        let _ = self.line.flush_tx_nb();
    }
}

impl Device for Print {
    fn call(&mut self, function: Function, arguments: &[i32], program: &Program) -> Option<i32> {
        print::call(self, function, arguments, program)
    }
}
