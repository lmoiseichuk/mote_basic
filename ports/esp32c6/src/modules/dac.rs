//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `dac`: `dac.write 0, value` makes a voltage at GPIO2, from 0 for ground to 4095 for the supply.
//!
//! The chip has no real DAC. A timer switches the pin on and off nearly 20,000 times a second, and the value says for
//! how much of the time it is on. Behind a resistor of 10 kilohms and a capacitor of 1 microfarad this is a
//! voltage. In light sleep the timer stands still, so the voltage holds only while the program is awake.

use crate::pins;
use esp_hal::gpio::{DriveMode, NoPin, OutputSignal};
use esp_hal::ledc::channel::{self, Channel, ChannelHW, ChannelIFace};
use esp_hal::ledc::timer::{self, LSClockSource, TimerIFace};
use esp_hal::ledc::{LSGlobalClkSource, Ledc, LowSpeed};
use esp_hal::peripherals::LEDC;
use esp_hal::time::Rate;
use mote_machine::function::{self, Function};
use mote_machine::interpreter::Device;
use mote_machine::program::Program;

const PIN: usize = 2;
const LARGEST: i32 = 4095;

pub struct Dac {
    is_started: bool,
}

impl Dac {
    /// The timer is not started before the program needs it.
    pub fn new() -> Dac {
        Dac { is_started: false }
    }

    fn write(&mut self, value: i32) {
        if !self.is_started {
            self.is_started = true;
            start();
        }
        // One period has 4096 steps. So that the largest value means always on, it counts one more.
        let steps = match value.clamp(0, LARGEST) {
            LARGEST => LARGEST + 1,
            smaller => smaller,
        };
        channel().set_duty_hw(steps as u32);
        pins::send(PIN, OutputSignal::LEDC_LS_SIG0);
    }
}

impl Device for Dac {
    fn call(&mut self, function: Function, arguments: &[i32], _: &Program) -> Option<i32> {
        match (function, arguments) {
            (function::DAC_WRITE, [0, value]) => self.write(*value),
            _ => return None,
        }
        Some(0)
    }
}

/// The channel of the timer. All its settings are in the chip, so it can be made anew whenever it is needed. It
/// does not know the pin, because `pins` connects that.
fn channel() -> Channel<'static, LowSpeed> {
    Channel::new(channel::Number::Channel0, NoPin)
}

/// Set the timer and the channel, with the pin off.
fn start() {
    // SAFETY: only this module uses this part of the chip.
    let mut leds = Ledc::new(unsafe { LEDC::steal() });
    leds.set_global_slow_clock(LSGlobalClkSource::APBClk);
    let mut timer = leds.timer::<LowSpeed>(timer::Number::Timer0);
    // These settings are possible, so there is no error to look at.
    let _ = timer.configure(timer::config::Config {
        duty: timer::config::Duty::Duty12Bit,
        clock_source: LSClockSource::APBClk,
        // The faster, the smoother the voltage is. This is as fast as it goes with 4096 steps: 19,531 times a
        // second, because the timer runs with 80 MHz. esp-hal 1.2 takes it for 40 and needs half of that here.
        frequency: Rate::from_hz(9_765),
    });
    let _ =
        channel().configure(channel::config::Config { timer: &timer, duty_pct: 0, drive_mode: DriveMode::PushPull });
}
