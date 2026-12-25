//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The board: the modules that this firmware was built with.
//!
//! A module is a [`Device`], just like the whole board: it answers the device functions that it knows and
//! gives `None` to all others. Two devices together are a device again, which asks the second one if the first
//! has no answer. If none of them has one, the program gets its own.

use mote_machine::interpreter::{Device, NoDevice};

/// Start all modules, and put them together. There is none yet.
pub fn new() -> impl Device {
    NoDevice
}
