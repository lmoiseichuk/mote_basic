//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! What a calculation or a step reads and changes. This decides whether two of them may change places.

use crate::tree::{Expression, Limit, Outline, Step, Variable};
use std::collections::HashSet;

/// Everything that something may read and change.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Effects {
    pub reads: HashSet<Variable>,
    pub changes: HashSet<Variable>,
    pub reads_arrays: HashSet<usize>,
    pub changes_arrays: HashSet<usize>,
    /// It has to do with the world outside: it calls a device function or takes a `data` value. Or it may never come
    /// back, and then nothing behind it happens. The order of such things has to stay.
    pub acts: bool,
}

impl Effects {
    pub fn add(&mut self, other: &Effects) {
        self.reads.extend(&other.reads);
        self.changes.extend(&other.changes);
        self.reads_arrays.extend(&other.reads_arrays);
        self.changes_arrays.extend(&other.changes_arrays);
        self.acts |= other.acts;
    }

    /// Whether the two may change places: neither changes what the other one reads or changes.
    pub fn can_swap_with(&self, other: &Effects) -> bool {
        let leaves_alone = |one: &Effects, other: &Effects| {
            one.changes.is_disjoint(&other.reads)
                && one.changes.is_disjoint(&other.changes)
                && one.changes_arrays.is_disjoint(&other.reads_arrays)
                && one.changes_arrays.is_disjoint(&other.changes_arrays)
        };
        !(self.acts && other.acts) && leaves_alone(self, other) && leaves_alone(other, self)
    }

    /// Whether nothing is missing if it does not happen, apart from its result.
    pub fn changes_nothing(&self) -> bool {
        self.changes.is_empty() && self.changes_arrays.is_empty() && !self.acts
    }
}

/// What a call of each part of the program does, with everything that is called from there.
pub fn of_parts(outline: &Outline) -> Vec<Effects> {
    let mut parts = vec![Effects::default(); outline.parts.len()];
    // A procedure that calls itself can go on for ever. So can every loop, which is a jump back.
    for (part, effects) in outline.parts.iter().zip(&mut parts) {
        let mut passed = HashSet::new();
        for (_, step) in &part.steps {
            match step {
                Step::Label(label) => {
                    passed.insert(*label);
                }
                Step::Next(..) | Step::End | Step::Gosub(_) | Step::Return => effects.acts = true,
                Step::Jump(label) | Step::JumpIf(_, _, label) if passed.contains(label) => effects.acts = true,
                _ => {}
            }
        }
    }
    for (part, effects) in parts.iter_mut().enumerate() {
        effects.acts |= calls_itself(outline, part);
    }
    // What a procedure does includes what the called ones do. So this goes on until nothing new is found.
    loop {
        let mut changed = false;
        for (number, part) in outline.parts.iter().enumerate() {
            let mut effects = parts[number].clone();
            for (_, step) in &part.steps {
                effects.add(&of_step(step, &parts));
            }
            // Nobody else sees a procedure's own variables.
            effects.reads.retain(|variable| matches!(variable, Variable::Program(_)));
            effects.changes.retain(|variable| matches!(variable, Variable::Program(_)));
            if effects != parts[number] {
                parts[number] = effects;
                changed = true;
            }
        }
        if !changed {
            return parts;
        }
    }
}

/// Whether calls lead from a part back to itself.
pub fn calls_itself(outline: &Outline, part: usize) -> bool {
    let mut found = outline.called_from(part);
    let mut next = 0;
    // The list grows while the loop walks through it.
    while next < found.len() {
        if found[next] == part {
            return true;
        }
        for called in outline.called_from(found[next]) {
            if !found.contains(&called) {
                found.push(called);
            }
        }
        next += 1;
    }
    false
}

/// What a step does, with all its calculations.
pub fn of_step(step: &Step, parts: &[Effects]) -> Effects {
    let mut effects = Effects::default();
    for value in step.values() {
        effects.add(&of_value(value, parts));
    }
    match step {
        Step::Set(variable, _) => {
            effects.changes.insert(*variable);
        }
        Step::SetElement(array, ..) => {
            effects.changes_arrays.insert(*array);
        }
        Step::Next(variable, limit, _) => {
            effects.reads.insert(*variable);
            effects.changes.insert(*variable);
            if let Limit::Variable(limit) = limit {
                effects.reads.insert(*limit);
            }
        }
        Step::Call(procedure, _) => effects.add(&parts[procedure + 1]),
        Step::Device(..) | Step::Restore(_) | Step::End => effects.acts = true,
        _ => {}
    }
    effects
}

/// What a calculation does, with all calculations inside it.
pub fn of_value(expression: &Expression, parts: &[Effects]) -> Effects {
    let mut effects = without_inner(expression, parts);
    for inner in expression.inner() {
        effects.add(&of_value(inner, parts));
    }
    effects
}

/// What happens once the calculations inside this one are done.
fn without_inner(expression: &Expression, parts: &[Effects]) -> Effects {
    let mut effects = Effects::default();
    match expression {
        Expression::Variable(variable) => {
            effects.reads.insert(*variable);
        }
        Expression::Element(array, _) => {
            effects.reads_arrays.insert(*array);
        }
        Expression::Call(procedure, _) => effects.add(&parts[procedure + 1]),
        Expression::Device(..) | Expression::Read => effects.acts = true,
        Expression::Number(_) | Expression::Text(_) | Expression::One(..) | Expression::Two(..) => {}
    }
    effects
}

/// Collect what happens in a calculation before the machine comes to `wanted`, one of the calculations inside it. Gives
/// whether it does come there.
pub fn comes_before(value: &Expression, wanted: &Expression, parts: &[Effects], before: &mut Effects) -> bool {
    if value == wanted {
        return true;
    }
    for inner in value.inner() {
        if comes_before(inner, wanted, parts, before) {
            return true;
        }
    }
    before.add(&without_inner(value, parts));
    false
}
