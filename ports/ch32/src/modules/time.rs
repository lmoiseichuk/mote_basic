//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `time`: `sleep` in seconds, as deep as the chip can, and `time.pause` in milliseconds.
//!
//! In deep sleep only the slow clock runs. The memory and the pins stay as they are, and the wake-up unit counts
//! until it is time to go on.
//!
//! **The slow clock is not exact.** On the CH32V002 it may have 90,000 to 172,000 ticks a second. So it is measured
//! before every sleep, against the processor's clock.

use crate::chip::deep_sleep::{self, SLOW_CLOCK, WAKE_UP_EVENT, WAKE_UP_UNIT};
use crate::clock::{self, TICKS_PER_MILLISECOND, TICKS_PER_SECOND};
use ch32_metapac::common::{Reg, RW};
use ch32_metapac::{EXTI, PFIC};
use mote_machine::function::{self, Function};
use mote_machine::interpreter::Device;
use mote_machine::program::Program;
use mote_modules::sleep::{next_period, Period};

/// This register says how deep a deep sleep is. The manuals call it standby with this bit and stop without. The
/// register has the same place on all of these chips, but ch32-metapac does not know it on all of them.
const POWER: Reg<u32, RW> = register(0x4000_7000);
const STANDBY: u32 = 1 << 1;

/// The wake-up unit also is the same everywhere: a switch, the number it counts to, and the divider of its clock.
const SWITCH: Reg<u32, RW> = register(WAKE_UP_UNIT);
const COUNT: Reg<u32, RW> = register(WAKE_UP_UNIT + 4);
const DIVIDER: Reg<u32, RW> = register(WAKE_UP_UNIT + 8);
const ON: u32 = 1 << 1;
const OFF: u32 = 0;

/// The register at an address.
const fn register(address: usize) -> Reg<u32, RW> {
    // SAFETY: only the four addresses above come here, and the chip has a register of 32 bits at each of them.
    unsafe { Reg::from_ptr(address as *mut u32) }
}

pub struct Time;

impl Time {
    pub fn new() -> Time {
        deep_sleep::start();
        EXTI.evenr().modify(|w| w.set_mr(WAKE_UP_EVENT, true));
        EXTI.ftenr().modify(|w| w.set_tr(WAKE_UP_EVENT, true));
        if deep_sleep::IS_STANDBY {
            POWER.modify(|w| *w |= STANDBY);
        }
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
    deep_sleep::before();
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
    deep_sleep::after();
}

/// How fast the slow clock is: 512 of its ticks, a few milliseconds, measured with the processor's clock.
fn slow_ticks_per_second() -> u32 {
    let (slowest, fastest) = SLOW_CLOCK;
    if slowest == fastest {
        // On this chip it is not a clock of its own, so there is nothing to measure.
        return fastest;
    }
    clock::set();
    let start = clock::now();
    nap(Period { divider: 10, count: 1 }, false);
    let measured = 512 * TICKS_PER_SECOND / clock::now().wrapping_sub(start);
    // What the datasheet allows. If something else woke the chip too early, the sleep will at least not be
    // absurdly long.
    measured.clamp(slowest, fastest)
}

/// Sleep for one period of the wake-up unit. Only a deep sleep stops the processor's clock.
fn nap(period: Period, deep: bool) {
    DIVIDER.write_value(u32::from(period.divider));
    // The unit counts from 0, so it is there one tick after the number given here.
    COUNT.write_value(u32::from(period.count) - 1);
    SWITCH.write_value(ON);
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
    SWITCH.write_value(OFF);
}

/// Keep the clock of the chip's debug part running in sleep, so that the probe can reach it.
#[cfg(feature = "probe")]
fn stay_reachable() {
    // SAFETY: this register only says what happens to the clocks while the chip sleeps: bit 0 in light
    // sleep, bit 2 in standby.
    unsafe { core::arch::asm!("csrsi 0x7c0, 0b101") }
}
