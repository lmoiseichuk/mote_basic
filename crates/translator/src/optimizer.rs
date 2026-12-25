//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The optimizer makes a program shorter, before its instructions are written.
//!
//! What a program does stays the same: it calls the same device functions, in the same order and with the same
//! values. The interpreter knows nothing of all this, so nothing here costs flash on a sensor.
//!
//! - [`paths`] -- what never runs, and jumps that can be spared
//! - [`values`] -- what variables hold, and variables that can be spared
//! - [`calculations`] -- shorter ways to calculate the same
//! - [`effects`] -- what calculations and steps read and change, for the others

mod calculations;
mod effects;
mod paths;
mod values;

use crate::tree::Outline;

pub fn optimize(outline: &mut Outline) {
    clean(outline);
    // Every round can make something new superfluous. The number is only there to be sure of an end.
    for _ in 0..20 {
        let before: Vec<_> = outline.parts.iter().map(|part| part.steps.clone()).collect();
        let effects = effects::of_parts(outline);
        values::use_known(outline, &effects);
        calculations::simplify(outline);
        values::use_directly(outline, &effects);
        values::spare_unread(outline, &effects);
        clean(outline);
        if outline.parts.iter().map(|part| &part.steps).eq(&before) {
            return;
        }
    }
}

fn clean(outline: &mut Outline) {
    for part in &mut outline.parts {
        part.steps = paths::clean(&part.steps);
    }
}
