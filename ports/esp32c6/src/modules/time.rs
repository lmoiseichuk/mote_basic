//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `time`: `sleep` in seconds, as deep as the chip can without forgetting anything, and `time.pause`
//! in milliseconds.
//!
//! In light sleep the memory and the pins stay as they are, and only a slow clock runs. esp-hal measures it, so the
//! sleep has the right length.
//!
//! **Light sleep cuts the USB cable off.** So while a computer is at the other end, `sleep` only waits.

use esp_hal::peripherals::{LPWR, USB_DEVICE};
use esp_hal::rtc_cntl::sleep::{LowPower, RtcSleepConfig};
use esp_hal::time::{Duration, Instant};
use mote_machine::function::{self, Function};
use mote_machine::interpreter::Device;
use mote_machine::program::Program;

pub struct Time {
    power: LowPower<'static>,
}

impl Time {
    pub fn new() -> Time {
        // SAFETY: only this module uses this part of the chip.
        Time { power: LowPower::new(unsafe { LPWR::steal() }) }
    }

    fn sleep(&mut self, seconds: i32) {
        // A negative number of seconds is no time at all.
        let end = Instant::now() + Duration::from_secs(seconds.max(0) as u64);
        while Instant::now() < end {
            match has_computer() {
                true => wait(Duration::from_millis(100)),
                false => {
                    self.power.set_wakeup_deadline(end);
                    self.power.sleep_light(RtcSleepConfig::default());
                }
            }
        }
    }
}

impl Device for Time {
    fn call(&mut self, function: Function, arguments: &[i32], _: &Program) -> Option<i32> {
        match (function, arguments) {
            (function::TIME_SLEEP, [seconds]) => self.sleep(*seconds),
            (function::TIME_PAUSE, [milliseconds]) => wait(Duration::from_millis((*milliseconds).max(0) as u64)),
            _ => return None,
        }
        Some(0)
    }
}

fn wait(duration: Duration) {
    let start = Instant::now();
    while start.elapsed() < duration {}
}

/// Whether there is a computer at the USB cable: it sends a number every millisecond, each larger by one.
fn has_computer() -> bool {
    let number = || USB_DEVICE::regs().fram_num().read().sof_frame_index().bits();
    let before = number();
    wait(Duration::from_millis(3));
    number() != before
}
