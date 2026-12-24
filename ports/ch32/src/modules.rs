//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The modules, one file each. Only those that were named for this firmware are built.

#[cfg(feature = "adc")]
pub mod adc;
#[cfg(feature = "pin")]
pub mod pin;
#[cfg(feature = "time")]
pub mod time;

// The module `print` has several forms. Whichever file it is, its name here is `print`, so nothing else in
// the firmware knows which one it has, and a BASIC program does not either.
#[cfg(feature = "print_serial")]
#[path = "modules/print_serial.rs"]
pub mod print;
