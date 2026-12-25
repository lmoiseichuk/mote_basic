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
//! - [`loops`] -- how a `for` loop begins
//! - [`attempts`] -- procedures in the place of their calls, where that is shorter
//! - [`effects`] -- what calculations and steps read and change, for the others

mod attempts;
mod calculations;
mod effects;
mod loops;
mod paths;
mod values;

use crate::complaint::Place;
use crate::tree::{Label, Outline, Step};
use calculations::simplified;

pub fn optimize(outline: &mut Outline) {
    let all: Vec<usize> = (0..outline.parts.len()).collect();
    shorten(outline, &all);
    // This comes behind the first questions that are not needed at all: `for i = 1 to 8` always has a first round.
    let effects = effects::of_parts(outline);
    loops::begin_with_next(outline, &effects);
    shorten(outline, &all);
    attempts::put_procedures_in_place(outline);
    attempts::exchange_numbers(outline);
}

/// Go through all passes until nothing changes any more: every one can make something new superfluous for the others.
fn shorten(outline: &mut Outline, parts: &[usize]) {
    for part in parts {
        clean(outline, *part);
    }
    let mut parts = parts.to_vec();
    // The number is only there to be sure of an end.
    for _ in 0..20 {
        let effects = effects::of_parts(outline);
        // Parts that are finished need no further round.
        parts.retain(|part| {
            let before = outline.parts[*part].steps.clone();
            values::use_known(outline, *part, &effects);
            calculations::simplify(outline, *part);
            values::use_directly(outline, *part, &effects);
            values::spare_unread(outline, *part, &effects);
            clean(outline, *part);
            outline.parts[*part].steps != before
        });
        if parts.is_empty() {
            return;
        }
    }
}

fn clean(outline: &mut Outline, part: usize) {
    let part = &mut outline.parts[part];
    part.steps = paths::clean(&part.steps);
}

/// A number that no label of this part has yet.
fn new_label(steps: &[(Place, Step)]) -> Label {
    let mut new = 0;
    for (_, step) in steps {
        if let Step::Label(label) = step {
            new = new.max(label + 1);
        }
    }
    new
}
