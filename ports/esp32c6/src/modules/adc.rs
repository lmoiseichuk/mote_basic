//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `adc`: `adc.read(channel)` gives 0 for ground and 4095 for 3.3 volts.
//!
//! The channels are the pins with the same number, GPIO0 to GPIO6.
//!
//! This converter does not compare with the supply, as those of the CH32 chips do, but with a fixed voltage of its
//! own. Every chip was measured in the factory, and esp-hal turns a reading into millivolts with the help of that.

use esp_hal::analog::adc::{self, AdcCalCurve, AdcChannel, AdcConfig, AdcPin, Attenuation};
use esp_hal::peripherals::{ADC1, GPIO0, GPIO1, GPIO2, GPIO3, GPIO4, GPIO5, GPIO6};
use esp_hal::time::{Duration, Instant};
use esp_hal::Blocking;
use mote_machine::function::{self, Function};
use mote_machine::interpreter::Device;
use mote_machine::program::Program;

/// The voltage for the reading 4095, in millivolts.
const FULL: i32 = 3300;

type Converter = adc::Adc<'static, ADC1<'static>, Blocking>;
/// A pin for the converter, with the numbers from the factory. For esp-hal every pin has a type of its own.
type Channel<P> = AdcPin<P, ADC1<'static>, AdcCalCurve<ADC1<'static>>>;

pub struct Adc {
    converter: Converter,
    channel_0: Channel<GPIO0<'static>>,
    channel_1: Channel<GPIO1<'static>>,
    channel_2: Channel<GPIO2<'static>>,
    channel_3: Channel<GPIO3<'static>>,
    channel_4: Channel<GPIO4<'static>>,
    channel_5: Channel<GPIO5<'static>>,
    channel_6: Channel<GPIO6<'static>>,
}

impl Adc {
    pub fn new() -> Adc {
        let mut settings = AdcConfig::new();
        // The converter itself measures up to about 1 volt. This setting lets it see less of the voltage, so that
        // it reaches up to 3.3 volts.
        let all = Attenuation::_11dB;
        // SAFETY: only this module uses the converter. The pins can also be used by others, and then the last one
        // decides what a pin does, as the program wants it.
        unsafe {
            Adc {
                channel_0: settings.enable_pin_with_cal(GPIO0::steal(), all),
                channel_1: settings.enable_pin_with_cal(GPIO1::steal(), all),
                channel_2: settings.enable_pin_with_cal(GPIO2::steal(), all),
                channel_3: settings.enable_pin_with_cal(GPIO3::steal(), all),
                channel_4: settings.enable_pin_with_cal(GPIO4::steal(), all),
                channel_5: settings.enable_pin_with_cal(GPIO5::steal(), all),
                channel_6: settings.enable_pin_with_cal(GPIO6::steal(), all),
                converter: adc::Adc::new(ADC1::steal(), settings),
            }
        }
    }
}

impl Device for Adc {
    fn call(&mut self, function: Function, arguments: &[i32], _: &Program) -> Option<i32> {
        match (function, arguments) {
            (function::ADC_READ, [0]) => read(&mut self.converter, &mut self.channel_0),
            (function::ADC_READ, [1]) => read(&mut self.converter, &mut self.channel_1),
            (function::ADC_READ, [2]) => read(&mut self.converter, &mut self.channel_2),
            (function::ADC_READ, [3]) => read(&mut self.converter, &mut self.channel_3),
            (function::ADC_READ, [4]) => read(&mut self.converter, &mut self.channel_4),
            (function::ADC_READ, [5]) => read(&mut self.converter, &mut self.channel_5),
            (function::ADC_READ, [6]) => read(&mut self.converter, &mut self.channel_6),
            // Any other channel does not exist, and the program gets its own answer.
            _ => None,
        }
    }
}

/// `impl Trait` in the place of a type stands for "any pin that is a channel of the converter".
fn read(converter: &mut Converter, channel: &mut Channel<impl AdcChannel>) -> Option<i32> {
    let start = Instant::now();
    // The first call begins a conversion, and the others ask whether it is finished. Nothing in this firmware
    // waits without an end, because a sensor that hangs is lost.
    while start.elapsed() < Duration::from_millis(10) {
        if let Ok(millivolts) = converter.read_oneshot(channel) {
            let value = i32::from(millivolts) * 4095 / FULL;
            return Some(value.min(4095));
        }
    }
    None
}
