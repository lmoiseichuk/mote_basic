//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The beginning of `for` loops.

use super::effects::{of_step, Effects};
use super::simplified;
use crate::complaint::Place;
use crate::generator::length;
use crate::tree::{two, Expression, Label, Limit, Outline, Step, Variable};
use mote_machine::instruction as code;

/// `for i = 1 to n` asks before the first round whether there is one, and its `next` asks the same after every round.
/// So the loop can begin with its `next`, if `i` is one lower: `i = 0`, a jump to the `next`, and this makes it 1 and
/// asks. That is about three bytes shorter.
pub fn begin_with_next(outline: &mut Outline, effects: &[Effects]) {
    for part in 0..outline.parts.len() {
        // From the end to the beginning, so that a new label does not move what is still to come.
        for index in (0..outline.parts[part].steps.len()).rev() {
            let steps = &outline.parts[part].steps;
            let Some(Loop { start, next }) = find(steps, index, effects) else { continue };
            let (Step::Set(variable, Expression::Number(first)), Step::JumpIf(..)) = (&steps[start].1, &steps[index].1)
            else {
                continue;
            };
            // `checked_sub` gives `None` for the smallest number, which has none below it.
            let Some(below) = first.checked_sub(1) else { continue };
            let label = new_label(steps);
            let begin = Step::Set(*variable, Expression::Number(below));
            let jump = Step::Jump(label);
            let before = length(outline, &steps[start].1) + length(outline, &steps[index].1);
            if length(outline, &begin) + length(outline, &jump) >= before {
                continue;
            }
            let steps = &mut outline.parts[part].steps;
            let place = steps[next].0;
            steps[start].1 = begin;
            steps[index].1 = jump;
            steps.insert(next, (place, Step::Label(label)));
        }
    }
}

/// Where the parts of a loop stand: the step that gives the variable its first value, and the `next`.
struct Loop {
    start: usize,
    next: usize,
}

/// See whether the step `test` is the first question of a `for` loop.
fn find(steps: &[(Place, Step)], test: usize, effects: &[Effects]) -> Option<Loop> {
    let Step::JumpIf(condition, false, exit) = &steps[test].1 else { return None };
    // The loop begins right behind the question, and it ends right in front of the place where the jump leads to.
    let next = (test + 1..steps.len()).find(|index| match &steps[*index].1 {
        Step::Next(_, _, top) => {
            labels_at(steps, test + 1).any(|label| label == *top)
                && labels_at(steps, index + 1).any(|label| label == *exit)
        }
        _ => false,
    })?;
    let Step::Next(variable, limit, _) = &steps[next].1 else { return None };
    let end = match limit {
        Limit::Number(number) => Expression::Number(i32::from(*number)),
        Limit::Variable(variable) => Expression::Variable(*variable),
    };
    // Between the first value and the question, only the end of the loop is calculated.
    let mut start = test.checked_sub(1)?;
    while !sets(&steps[start].1, *variable) {
        let Step::Set(..) = &steps[start].1 else { return None };
        let own = of_step(&steps[start].1, effects);
        if own.reads.contains(variable) || own.changes.contains(variable) {
            return None;
        }
        start = start.checked_sub(1)?;
    }
    let Step::Set(_, first) = &steps[start].1 else { return None };
    // The question may stand there with the variable itself or with its first value.
    let asks =
        |value: Expression| simplified(two(code::LESS_OR_EQUAL, value, end.clone())) == simplified(condition.clone());
    if asks(Expression::Variable(*variable)) || asks(first.clone()) {
        Some(Loop { start, next })
    } else {
        None
    }
}

fn sets(step: &Step, variable: Variable) -> bool {
    matches!(step, Step::Set(set, _) if *set == variable)
}

/// The labels that stand side by side from here on.
fn labels_at(steps: &[(Place, Step)], from: usize) -> impl Iterator<Item = Label> + '_ {
    // `map_while` ends at the first step that is not a label.
    steps[from..].iter().map_while(|(_, step)| match step {
        Step::Label(label) => Some(*label),
        _ => None,
    })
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
