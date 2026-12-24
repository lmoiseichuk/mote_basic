//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The processor's clock, and time measured with it.

use ch32_metapac::rcc::vals::{Hpre, Sw};
use ch32_metapac::systick::vals::Stclk;
use ch32_metapac::{FLASH, PFIC, RCC, SYSTICK};

/// 8 MHz, as after a reset. More would cost more current, and a sensor has time.
pub const TICKS_PER_SECOND: u32 = 8_000_000;
#[allow(dead_code)] // the core alone does not need it, and neither do some modules
pub const TICKS_PER_MILLISECOND: u32 = TICKS_PER_SECOND / 1_000;
#[allow(dead_code)]
pub const TICKS_PER_MICROSECOND: u32 = TICKS_PER_SECOND / 1_000_000;

/// Set the clock, and let a counter run with it.
///
/// This is the state after a reset, and in the field nothing changes it. The probe does: while it looks at the
/// chip the clock is 48 MHz, and afterwards it stays at 24. So this is called again and again, wherever time
/// matters. Calling it once more does no harm.
pub fn set() {
    // HSI is the chip's own clock of 24 MHz, and a third of it is used.
    RCC.cfgr0().write(|w| {
        w.set_sw(Sw::HSI);
        w.set_hpre(Hpre::DIV3);
    });
    while RCC.cfgr0().read().sws() != Sw::HSI {}
    RCC.ctlr().modify(|w| w.set_pllon(false));
    FLASH.actlr().modify(|w| w.set_latency(0));
    SYSTICK.ctlr().write(|w| {
        w.set_stclk(Stclk::HCLK);
        w.set_ste(true);
    });
}

/// The counter. It begins again at 0 after nine minutes.
#[allow(dead_code)]
pub fn now() -> u32 {
    SYSTICK.cnt().read()
}

/// Wait until the counter has reached this value.
#[allow(dead_code)]
pub fn wait_until(moment: u32) {
    // The difference as a number with a sign is right even when the counter has begun again in between.
    while (now().wrapping_sub(moment) as i32) < 0 {}
}

/// Wait until something has happened, but never longer than 10 milliseconds. Gives `false` if it did not.
///
/// Nothing in this firmware waits without an end, because a sensor that hangs is lost.
#[allow(dead_code)]
pub fn wait_for(happened: impl Fn() -> bool) -> bool {
    let start = now();
    while !happened() {
        if now().wrapping_sub(start) > 10 * TICKS_PER_MILLISECOND {
            return false;
        }
    }
    true
}

/// Stop the processor until something happens.
pub fn rest() {
    // SAFETY: `wfi` means "wait for interrupt" and changes nothing.
    unsafe { core::arch::asm!("wfi") }
}

/// Begin again, as after a reset.
pub fn restart() -> ! {
    PFIC.sctlr().modify(|w| w.set_sysreset(true));
    loop {
        rest();
    }
}
