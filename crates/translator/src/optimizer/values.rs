//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! What variables hold.

use super::effects::{of_step, of_value, Effects};
use super::paths::ways;
use crate::assembler::number;
use crate::generator::length_of_value;
use crate::tree::{one, two, Expression, Outline, Step, Variable};
use mote_machine::instruction as code;
use std::collections::HashMap;

// ---- What is known ----

/// What is known about some variables at one place of the program: a variable holds a fixed number, or the same as
/// another variable.
type Known = HashMap<Variable, Expression>;

/// Put in what is known about a variable instead of reading it, and leave out steps that change nothing.
pub fn use_known(outline: &mut Outline, effects: &[Effects]) {
    for part in 0..outline.parts.len() {
        let before = known_before(outline, part, effects);
        let mut kept = Vec::new();
        for ((place, step), known) in outline.parts[part].steps.iter().zip(before) {
            let mut step = step.clone();
            // `None`: nothing leads here.
            if let Some(known) = known {
                let known = known_inside(&step, known, effects);
                for value in step.values_mut() {
                    *value = put_in(outline, value, &known);
                }
                if let Step::Set(variable, value) = &step {
                    let already = known.get(variable);
                    let same = fixed(value, &known).is_some_and(|number| already == Some(&Expression::Number(number)));
                    if same || already == Some(value) || *value == Expression::Variable(*variable) {
                        continue;
                    }
                }
            }
            kept.push((*place, step));
        }
        outline.parts[part].steps = kept;
    }
}

/// What is known in front of every step of a part. `None` for a step to which nothing leads.
///
/// Where several ways come together, only that is known which is the same on all of them. So this follows the ways
/// until nothing changes any more: with every round a little less is known.
fn known_before(outline: &Outline, part: usize, effects: &[Effects]) -> Vec<Option<Known>> {
    let steps = &outline.parts[part].steps;
    let ways = ways(steps);
    let mut before: Vec<Option<Known>> = vec![None; steps.len()];
    if steps.is_empty() {
        return before;
    }
    before[0] = Some(known_at_start(outline, part, effects));
    let mut waiting = vec![0];
    while let Some(index) = waiting.pop() {
        let Some(known) = before[index].clone() else { continue };
        let step = &steps[index].1;
        let after = known_after(outline, step, known, effects);
        for (number, next) in ways[index].iter().enumerate() {
            let mut arriving = after.clone();
            if let Step::JumpIf(condition, wanted, _) = step {
                // The first way is the one without the jump.
                learn(condition, (number == 1) == *wanted, &mut arriving);
            }
            match before.get_mut(*next) {
                Some(Some(earlier)) => {
                    let count = earlier.len();
                    earlier.retain(|variable, value| arriving.get(variable) == Some(value));
                    if earlier.len() < count {
                        waiting.push(*next);
                    }
                }
                Some(place) => {
                    *place = Some(arriving);
                    waiting.push(*next);
                }
                None => {}
            }
        }
    }
    before
}

/// Every variable begins with 0. In a procedure that is true for its own ones, without the arguments, and for those of
/// the program that nothing ever changes.
fn known_at_start(outline: &Outline, part: usize, effects: &[Effects]) -> Known {
    let mut known = Known::new();
    for number in 0..outline.variables.len() {
        let variable = Variable::Program(number);
        if part == 0 || !effects.iter().any(|effects| effects.changes.contains(&variable)) {
            known.insert(variable, Expression::Number(0));
        }
    }
    for number in outline.parts[part].arguments..outline.parts[part].own.len() {
        known.insert(Variable::Own(number), Expression::Number(0));
    }
    known
}

/// What is known during a step: a procedure that is called in it may change some variables, and nobody knows whether
/// they are read before or behind that.
fn known_inside(step: &Step, mut known: Known, effects: &[Effects]) -> Known {
    for value in step.values() {
        for variable in of_value(value, effects).changes {
            forget(&mut known, variable);
        }
    }
    known
}

/// What is known behind a step.
fn known_after(outline: &Outline, step: &Step, known: Known, effects: &[Effects]) -> Known {
    let mut known = known_inside(step, known, effects);
    let new = match step {
        Step::Set(_, value) => match (fixed(value, &known), put_in(outline, value, &known)) {
            (Some(number), _) => Some(Expression::Number(number)),
            (None, Expression::Variable(other)) => Some(Expression::Variable(other)),
            _ => None,
        },
        _ => None,
    };
    for variable in of_step(step, effects).changes {
        forget(&mut known, variable);
    }
    if let (Step::Set(variable, _), Some(new)) = (step, new) {
        if new != Expression::Variable(*variable) {
            known.insert(*variable, new);
        }
    }
    known
}

fn forget(known: &mut Known, variable: Variable) {
    known.remove(&variable);
    known.retain(|_, value| *value != Expression::Variable(variable));
}

/// Behind `if x = 5` it is known what `x` is, as long as the condition was true.
fn learn(condition: &Expression, is_true: bool, known: &mut Known) {
    let (variable, number) = match condition {
        Expression::Variable(variable) if !is_true => (*variable, 0),
        Expression::Two(comparison, left, right) => {
            let equal = matches!((*comparison, is_true), (code::EQUAL, true) | (code::NOT_EQUAL, false));
            match (left.as_ref(), right.as_ref()) {
                (Expression::Variable(variable), Expression::Number(number)) if equal => (*variable, *number),
                _ => return,
            }
        }
        _ => return,
    };
    forget(known, variable);
    known.insert(variable, Expression::Number(number));
}

/// The result of a calculation, if everything in it is known.
fn fixed(value: &Expression, known: &Known) -> Option<i32> {
    match value {
        Expression::Number(number) => Some(*number),
        Expression::Variable(variable) => match known.get(variable) {
            Some(Expression::Number(number)) => Some(*number),
            _ => None,
        },
        Expression::One(instruction, value) => match one(*instruction, Expression::Number(fixed(value, known)?)) {
            Expression::Number(number) => Some(number),
            _ => None,
        },
        Expression::Two(instruction, left, right) => {
            let (left, right) = (Expression::Number(fixed(left, known)?), Expression::Number(fixed(right, known)?));
            match two(*instruction, left, right) {
                Expression::Number(number) => Some(number),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The same calculation with everything put in that is known and no longer than what it replaces.
fn put_in(outline: &Outline, value: &Expression, known: &Known) -> Expression {
    if let Some(result) = fixed(value, known) {
        if number(result).len() <= length_of_value(outline, value) {
            return Expression::Number(result);
        }
    }
    let mut better = value.clone();
    for inner in better.inner_mut() {
        *inner = put_in(outline, inner, known);
    }
    match better {
        Expression::Variable(variable) => match known.get(&variable) {
            Some(Expression::Variable(other)) => Expression::Variable(*other),
            _ => better,
        },
        // Once more through these two, because they know simpler forms.
        Expression::One(instruction, value) => one(instruction, *value),
        Expression::Two(instruction, left, right) => two(instruction, *left, *right),
        _ => better,
    }
}
