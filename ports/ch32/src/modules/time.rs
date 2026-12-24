//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `time`: `sleep` in seconds, as deep as the chip can, and `time.pause` in milliseconds.
//!
//! In deep sleep, which the manual calls standby, only the slow clock runs. The memory and the pins stay as
//! they are, and the wake-up unit counts until it is time to go on.
//!
//! **The slow clock is not exact.** The datasheet allows 90,000 to 172,000 ticks a second. So it is measured
//! before every sleep, against the processor's clock.
//!
//! **It also depends on the voltage of the processor core.** While the chip is awake that is 1.2 V, and in deep
//! sleep 1.0 V, where the slow clock runs a tenth faster. So `sleep` lowers the voltage before it measures.

use crate::clock::{self, TICKS_PER_MILLISECOND, TICKS_PER_SECOND};
use ch32_metapac::{EXTI, PFIC, PWR, RCC};
use mote_machine::function::{self, Function};
use mote_machine::interpreter::Device;
use mote_machine::program::Program;
use mote_modules::sleep::{next_period, Period};

/// The wake-up unit reports to the processor as event line 9.
const WAKE_UP: usize = 9;

/// Two settings of the voltage regulator for the processor core: 1.2 V, as after a reset, and 1.0 V. The
/// manual advises against running a program at 1.0 V only in a third one, 0b11.
const NORMAL_VOLTAGE: u8 = 0b10;
const LOW_VOLTAGE: u8 = 0b01;

pub struct Time;

impl Time {
    pub fn new() -> Time {
        RCC.pb1pcenr().modify(|w| w.set_pwren(true));
        RCC.rstsckr().modify(|w| w.set_lsion(true));
        EXTI.evenr().modify(|w| w.set_mr(WAKE_UP, true));
        EXTI.ftenr().modify(|w| w.set_tr(WAKE_UP, true));
        // This makes the deep sleep standby.
        PWR.ctlr().modify(|w| w.set_pdds(true));
        // In deep sleep the probe cannot reach the chip. So there is a second after the start in which it
        // can, whatever the program does.
        pause(1000);
        Time
    }
}

impl Device for Time {
    fn call(&mut self, function: Function, arguments: &[i32], _: &Program) -> Option<i32> {
        match (function, arguments) {
            (function::TIME_SLEEP, [seconds]) => sleep(*seconds),
            (function::TIME_PAUSE, [milliseconds]) => pause(*milliseconds),
            _ => return None,
        }
        Some(0)
    }
}

fn pause(milliseconds: i32) {
    clock::set();
    // From one millisecond to the next. The moment moves on by exactly one each time, so the small delays
    // of the loop do not add up.
    let mut moment = clock::now();
    for _ in 0..milliseconds {
        moment = moment.wrapping_add(TICKS_PER_MILLISECOND);
        clock::wait_until(moment);
    }
}

fn sleep(seconds: i32) {
    PWR.ctlr().modify(|w| w.set_ldo_mode(LOW_VOLTAGE));
    let mut left = seconds;
    while left > 0 {
        // An hour at a time: the ticks of a day would not fit into 32 bits, and the slow clock changes with
        // the temperature.
        let part = left.min(3600);
        left -= part;
        let mut ticks = part as u32 * slow_ticks_per_second();
        while let Some(period) = next_period(&mut ticks) {
            nap(period, true);
        }
    }
    PWR.ctlr().modify(|w| w.set_ldo_mode(NORMAL_VOLTAGE));
}

/// How fast the slow clock is: 512 of its ticks, about 5 milliseconds, measured with the processor's clock.
fn slow_ticks_per_second() -> u32 {
    clock::set();
    let start = clock::now();
    nap(Period { divider: 10, count: 1 }, false);
    let measured = 512 * TICKS_PER_SECOND / clock::now().wrapping_sub(start);
    // What the datasheet allows. If something else woke the chip too early, the sleep will at least not be
    // absurdly long.
    measured.clamp(90_000, 172_000)
}

/// Sleep for one period of the wake-up unit. Only a deep sleep stops the processor's clock.
fn nap(period: Period, deep: bool) {
    PWR.awupsc().write(|w| w.set_awupsc(period.divider));
    // The unit counts from 0, so it is there one tick after the number given here.
    PWR.awuwr().write(|w| w.set_awuwr(period.count - 1));
    PWR.awucsr().write(|w| w.set_awuen(true));
    // Every time, because the probe takes this back when it lets go of the chip.
    #[cfg(feature = "probe")]
    stay_reachable();
    // This processor has an instruction that waits for an interrupt. With `wfitowfe` it waits for an
    // event instead, which needs no code that answers it. `setevent` is an event at once: the first
    // wait uses it up, together with any that is left over from before, and the second one really waits.
    PFIC.sctlr().modify(|w| {
        w.set_sleepdeep(deep);
        w.set_wfitowfe(true);
        w.set_setevent(true);
    });
    clock::rest();
    clock::rest();
    PFIC.sctlr().modify(|w| {
        w.set_sleepdeep(false);
        w.set_wfitowfe(false);
    });
    PWR.awucsr().write(|w| w.set_awuen(false));
}

/// Keep the clock of the chip's debug part running in sleep, so that the probe can reach it.
#[cfg(feature = "probe")]
fn stay_reachable() {
    // SAFETY: this register only says what happens to the clocks while the chip sleeps: bit 0 in light
    // sleep, bit 2 in standby.
    unsafe { core::arch::asm!("csrsi 0x7c0, 0b101") }
}
