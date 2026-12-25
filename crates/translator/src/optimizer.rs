//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The optimizer makes a program shorter, before its instructions are written.
//!
//! What a program does stays the same: it calls the same device functions, in the same order and with the same
//! values. The interpreter knows nothing of all this, so nothing here costs flash on a sensor.
//!
//! - [`paths`] -- what never runs, and jumps that can be spared

mod paths;

use crate::tree::Outline;

pub fn optimize(outline: &mut Outline) {
    for part in &mut outline.parts {
        part.steps = paths::clean(&part.steps);
    }
}
